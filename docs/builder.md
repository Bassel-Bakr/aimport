# The builder

The page of `aimport app` (docs/app.md) can also change a scenario. It always works on a copy, so the original stays as it is.

## What it does

1. **Start.** Choose a scenario of either game and press "Edit a copy". The upper picture becomes the copy, the lower one is
   its conversion for the other game. Without "Convert to …" (docs/app.md), there is only the copy.
2. **Change.** Each change plays both versions again and writes the report anew. So the losses for the other game are there
   at once. Everything is allowed that the game of the copy can do, also if the other game cannot.
3. **Settings.** The panels on the left (see "The panels") have the settings of the scenario, the player, the weapons, the bots and
   their movement. The usual ones come first and have a plain name and a unit. All others follow under "More settings", with the names that
   the game uses. The mouse wheel changes numbers, and settings that change how a bot moves show that (see "What a setting does").
4. **Map.** A click in the upper picture selects a block, a spawn point, a zone or another mark, such as a waypoint. Spawn points are
   green and the other marks are grey, each with a line to where it looks. A volume in which bots appear also has the edges of its box, as large and as turned
   as it is. Behind walls, they are faint. What is selected has a light blue box in the picture, and its part of the panel is a card in the same colour with "Selected" above its name. A mark less than 50 cm from the camera is not drawn, because it would hide everything. Invisible walls, and blocks that kill or end the run, can only be selected while "Invisible walls"
   is on. Then:
   - Dragging it moves it on its height. With Shift, it moves up and down.
   - Dragging one of the six handles makes it longer or shorter at that side.
   - The panel has its middle, its size and its turn as numbers.
   - "Duplicate" puts a copy next to it, "Delete" or the key Del removes it.
   - "Add" puts something new where the middle of the upper picture looks: a cube, a ball, a cylinder, a ramp, an invisible wall, or
     a spawn point for bots or for the player. It stands on what is there, or hangs 10 m ahead if nothing is. Blocks are 1 m long.
   - Places and sizes snap to 10 cm. With Alt they do not. Nothing gets thinner than 0.1 cm, but what already is, such as a flat block,
     stays as it is when it is moved.
5. **Paths.** "Export" with "Path" (docs/app.md) opens a copy whose bot follows the marked stretch again and again. That is one
   change like all others: the pictures show it at once, and "Undo" takes it back.
6. **Spawns and shapes.** Spawn points, waypoints or any object of the map in a circle, a polygon or another shape, spread evenly, which
   stay one thing that can be moved, resized and changed later (see "Spawns and shapes").
7. **Shapes.** "Import a shape" in the panel of the map takes a picture, an SVG or a text and puts it where the
   middle of the upper picture looks: flat on a wall, or facing the player and standing on what is there. It becomes one of these:
   - **Prop:** a flat body with the colours of the picture, which nothing touches.
   - **Path:** its outline, which a bot follows again and again, like a path from "Export".
   - **Spawn points:** places for the bots, spread evenly over it.

   Each colour of a prop can be changed to any other. With "A bot follows it", the bot flies along the edge of the prop.
   "Edit shape" opens the same dialog again with everything as it was, also after the copy was saved and opened again. "Replace
   with a shape" at a wall puts a shape in its place. The list "Shapes" has all meshes of the map, also those of other tools.
8. **Lists of Aimbeast.** Three lists can be changed under the settings:
   - **Bots** of the scenario, each with its file, its group of spawn points and its weight. "Add" makes a copy of the last bot with a
     file of its own, so its settings can differ. Another name in "File" takes a bot that is installed instead.
   - **Events** of the scenario. All ten and their four actions are there. "Events Amount" says how many count, and "Actions that happen"
     how many of the actions of an event.
   - **Recoil pattern** of a weapon, as points to the right and down.
9. **Description and tags.** A panel has what the scenario says about itself (see below).
10. **Undo and redo.** "Undo" takes back the last change, as often as there are changes, also with Ctrl+Z. "Redo" makes it again, also with
    Ctrl+Y or Ctrl+Shift+Z, until there is a new change or somebody leaves the copy. "Throw away" takes back all after a second click. The
    page remembers the changes to a scenario until they are thrown away, also after it was closed.
11. **Save.** Writes the copy into the folders of its game under a new name, and its conversion into those of the other game if that is wanted. It never
   writes over the original. Other files that are there already need a second click and are kept in the backup folder.

## The panels

Everything about the copy is in panels: name and save, description, map, spawns and shapes, the settings of the scenario, the player, the
weapons, the bots, their movement and others, and what the scenario does not use. A panel is only there if the copy has something for it.

- **Fold.** A click on the heading opens or folds a panel. Each heading has an icon.
- **Move.** Dragging the handle in front of a heading moves the panel up or down, or to the right side, above the report. With the keyboard,
  the arrow keys do that while the handle has the focus. "Put the panels back" appears below them as soon as one has moved.
- **Resize.** Dragging the edge of the left or the right side makes it wider or narrower, and so do the arrow keys. A double click brings the
  usual width back.
- **Close.** The button at the top of a side closes it, and dragging its edge far enough does too. What stays is a bar with an icon for each
  panel or page, which opens the side there. Both sides also close while nobody edits a copy.

The browser remembers the widths, what is closed and where the panels are, for all scenarios together. Below 1280 pixels, the right side is below the
pictures, so it has no width of its own, and closing it leaves its tabs. A phone shows one side after the other, so nothing closes
there, and all panels are on the side of the copy.

**The mouse wheel.** It changes a number after the mouse has rested on it for a moment. Then the field has a ring. A field that only came
under the mouse because the panel scrolls does not count, so scrolling changes nothing. If that field has the focus,
it loses it, because the browser would change its number otherwise.

- A step is about a hundredth to a tenth of the number, such as 0.1 for 2.2 and 100 for 6600, and stays the same until the mouse leaves. With Shift, it is
  ten times as large, and with Alt a tenth. From 0, it is 100 for speeds, 10 for lengths, 0.1 for seconds and factors, and 1 otherwise.
  The arrow keys up and down take the same steps.
- A number that the file has without a point stays whole.
- Places and sizes in the map take 10 cm, and turns 5°. Alt makes that 1.
- A setting that is not negative does not become negative by the wheel. Typing it still works.
- The copy is made again when the wheel has stopped, so all steps together are one change for "Undo".

## What a setting does

The tip over the name of a setting says what it does and what it is called in the file. If it changes how bots move, the tip also has an animation. It starts after the mouse has rested there for half a second. The same bot
moves in it twice: with the value of now, and with a higher or lower one. Both are really played by the simulation, with the copy as it
is, so the animation shows what the setting does in this scenario.

- **Which settings.** Those whose prop (docs/app.md) says that they become one of these parts of the neutral scenario: `bot.patterns`,
  `bot.pattern_time`, `bot.patterns_in_order`, `bot.approach`, `bot.dash`, `bot.boost`, `character.movement` or `time_scale`. These are about 300
  settings of both games: strafes and their pauses, distance, jumps, crouching, reactions, walls, flying, dashes, launches,
  speed, acceleration, friction and gravity. In a group of the player or of a weapon they have none, because no bot has them there.
- **The other value.** Twice the number, or half of it if that changes nothing. "Shortest …" and "Smallest …" try half of it first, so that they stay below
  their partner. A 0 becomes 1, or 500 for lengths and speeds. A switch is turned around, and a choice takes the next one.
- **What it shows.** The bot as the player sees it, turned flat: left and right, up and down, larger when it is closer, with a trail of 1.5 s.
  Both pictures have the same scale. They show the bot whose way changes most, for 8 s without any hits.
- **No animation** if the bot is never more than 10 cm away from where it was with any of these values, for example because another setting turns this one off. The text stays then. The same goes for
  settings that only matter after a hit, because nobody shoots here.
- Somebody who asked their system for less motion sees both trails without movement.

## Spawns and shapes

A click on a shape in the panel "Spawns and shapes" puts it where the middle of the upper picture looks, flat on a wall or facing the
player. It is selected then, and the same buttons give it another form until "Done".

- **Spawn points** for the bots, **waypoints** which one bot follows round and round, like a path from "Export", or **objects** (see below).
- **Shape.** A line, a circle, a polygon with 3 to 24 corners, a box, a star with 3 to 24 tips, a wave, a spiral, or one of your own. Your own has up to 40 corners
  in a small field: dragging moves a corner, a click on an edge adds one, and a double click takes one away. For a picture, an SVG or
  text there is "Import a shape".
- **Where the points are.** "Edge" has the same distance along the line from one point to the next, "Corners" one at each corner, and "Filled" an even grid
  of triangles inside. There can be 1 to 500 points. A grid does not fit every number, so "Filled" takes the closest one that fits, and the panel says
  how many there are. Waypoints are only on the edge or the corners, and at least three.
- **One thing.** The shape has one box in the upper picture. Dragging it moves all of its points, and the handles make it wider or
  higher. The panel has its middle, its size and its turn as numbers. A click on any of its points selects the whole shape, and another click
  the single point, which can be moved like all others. The next change of the shape puts it back into its row.
- **More than one.** The list has all shapes of the copy, to select, duplicate or delete them. "Instead of the old ones" takes the spawn points of the same bots out of
  the map, as for an imported shape (see "Shapes"). It is on for the first shape and off for all others. If two shapes lead the same bot, it follows
  the later one.

A shape keeps its settings in the list of changes, with the points that come out. A new version takes the old points away and puts the new
ones there as one change for "Undo". If there are more shapes with spawn points, all of them are put back in their order, so that
"Instead of the old ones" of one never takes away another.

Waypoints stand away from the wall by the radius of the largest bot, so that it does not get stuck. In Aimbeast, they become launch pads or a block that moves, as for other
paths.

**Lay it flat** lets a standing shape lie, with its top away from the player, and "Stand it up" does the opposite. Its lowest point stays as high as it was.

**Objects.** Any object can stand at the points: a cube, a ball, a cylinder, a ramp, an invisible wall or a spawn point for the player, or one that is in
the map already. For that, "Copies in a shape" at a chosen item puts eight copies in a circle around it. This works for blocks, scenery, zones, launch
pads, imported shapes and pictures of text labels. The original stays and is no part of the shape.

- **Each** has a size and a turn, which are the same for all of them. They stand as they are, however the shape is turned. With "Turn along the edge",
  the right side of each one follows the edge, and all of them turn with the shape. On a lying shape they stand upright, and on a standing one they
  face the same way as the shape. A filled shape has no edge at its points, so they only turn with the shape there. The switch sets the own turn of each
  back to 0.
- **The original** counts as it was when somebody copied it. Later changes of it, or deleting it, change no copies.
- A click on a copy selects the whole shape, and another click the single object. It can be moved and changed until the next change of the shape, which
  puts it back into its row.
- An imported shape is copied with all its vertices, so many copies of a large one make a large file. Copies cannot be edited as shapes, only the original.
- In Aimbeast, teleporters cannot be copied, because others count on their numbers.

## How it works

The copy is not built from the neutral scenario that both games share, because the neutral scenario does not have
everything. Instead, the changes go into the files of the original, and all that nobody touched stays as it is. A `.sce`
keeps every other byte. The files of Aimbeast are packed again, so only what they contain stays the same:

| | KovaaKs | Aimbeast |
|---|---|---|
| Settings | lines `Key=Value` of the `.sce` | records of the `.scen` and of the files that it names |
| Blocks | objects of a JSON map, corners of an old one (see "Old maps") | entries of the `.map` |
| Name | `Name=` and the file name | the file name; all other files get names that start with it |

Something new has the same form as in the maps that the converters write. A new spawn point in KovaaKs is for the team of the player or for that
of the first bot. One in a Reflex map gets the same faces as most boxes there have. A new spawn point for bots in Aimbeast is in group 1.

An entry of a list is named like a setting, with colons: `Bots:1` is the second bot, and `Events:0:EventsTriggered:2:Weapon` the weapon of the
third action of the first event. The three lists of the bots grow and shrink together.

The page sends the number of the scenario and the list of all changes each time. The server makes them in their order and forgets them
again, so undo only means a shorter list. An item is named by its position in the map before the change.

A path in KovaaKs gives the bot a character and a movement of its own, so nothing else that used the old ones changes:

- The character is a copy with the speed of the path and an acceleration that gives it that speed at once. It flies, so that it follows the path up and
  down too.
- The movement only follows the waypoints and faces them. `NoDodging` is switched off, because a bot with it never uses its movement. A bot that
  waits for the first hit still does.
- The waypoints and one spawn point for the bot are new objects at the end of the map. A bot heads for the next waypoint before it is there, so each waypoint
  lies as much farther along the way (C-051), and the bot turns where the path does.
- Spawn points that were for everybody of the team name all old characters now, so that the bot only appears at its path.
- KovaaKs looks ten times a second whether a bot is at its waypoint, so a bot turns up to a twentieth of a second too early or too late: 25 cm beside
  the path at 500 cm/s, and 50 cm at 1,000 cm/s.
- The copy is played once for a round of the path. If its bot gets more than 25 cm away from the stretch, the dialog says how
  far.

Aimbeast has no paths, so a path in one of its scenarios becomes what the conversion makes of one:

- **A track of launch pads** (C-052), if nobody can get into it: the player cannot move, all other bots stand still away from it, and
  no wall is in the way. The copy is read as it is at that moment, and the same code as in a conversion builds the track, moves parts
  that cross each other into layers, and plays the bot along it for 60 s. Pads need some distance, so a track cannot follow a shape
  that is small for the body. If it passes a corner of the shape by more than 5% of its size, as the player sees it, it does not count.
- **An invisible block that goes round** (C-051) otherwise, if the scenario has only this bot, and one at a time. If nobody can kill the bot in a run, this comes first. After a kill, the next bot waits at the start until the block comes by again.
- If neither works, the change is refused, and the page says why. That only happens with several bots. A small bot overshoots
  sharp corners, because it turns up to a frame late, so a slower speed, a larger shape or fewer turns can help there.

What changes in the files:

- The bot stops moving by itself: `EnableBotMovement?` and `EnableBlink?` are off, and its events only happen (`EventChance_1`
  to `EventChance_5`) if they give or take points or time or end the run. It floats (`GravityScale` 0) and appears in the air
  just where its spawn point is (`SpawnInAir?` on, no height above the ground). Along a track, it does not die by itself any
  more (`LifeTime?`), because each life starts at the beginning of the path. All entries of the list of bots with this file
  follow the path, and a new path of the same file takes the place of the old one.
- For a track, these entries get a group of spawn points of their own, with one point at the start, so that the others appear where they did
  before. The launch pads are new and invisible, at the end of their list.
- On a block, the bot has its usual gravity (`GravityScale` 1), because it has to stand. The scenario gets `BotNumber` 1 and no threshold for spawns, and the map gets the block that moves and, if the bot can die, a small one below the start.
- With spawn points that are used in their order, only a single bot can get a path, because groups do not count then.
- If the bot is alone, no spawn point is blocked after a spawn, so that it can always come back to its start.

## Shapes

The page works out the shape itself, because a browser can read pictures, SVG files and fonts, so it works the same in the
version for the browser (docs/web.md). The change of the copy only has the result: a mesh with colours, the points of a path or
the places of spawn points. Nothing of the picture is uploaded or kept.

1. **Raster.** The browser draws the picture, the SVG or the text into a grid with at most 1024 cells on its longer side.
2. **Background.** What is transparent does not count. If nothing is, the colour that most cells of the border have is the
   background, if at least half of them look like it. So a photo keeps its sky. "Leave out the background" can be turned off.
3. **Colours.** The cells are sorted into a few colours, at most as many as the map has free surfaces (below). Each new colour is
   the one that brings the picture closest to the original. What only is a blend of two others at an edge gets none. Then
   somebody can give each colour another one. Two that become the same share a surface.
4. **Outlines.** The borders of each colour are traced along the edges of the cells and thinned (Douglas–Peucker). A border
   between two colours is thinned once for both, from one point where three colours meet to the next one, so no gap opens.
5. **Vertices.** Somebody says how many vertices the mesh may have, 3,000 at first. The page finds the smallest distance that
   lines may be off for which it needs no more. Spots with less than eight times the square of this distance in cells join
   their neighbours, so a small number is not spent on specks. The dialog also says how many vertices all details would take,
   and takes any number. A path has a number of turns in the same way, 50 at first.
6. **Layers.** Without a thickness, small areas lie in front of large ones, which then need no hole there. So most borders
   are only stored once, which saves 20 to 45 percent of the vertices. An area goes on behind a smaller neighbour if that
   makes its own border shorter. All layers together are as deep as 0.08 percent of the length of the shape, so nobody sees a
   gap and conversions still take it for flat. A shape with a thickness has no layers, but holes.
7. **Triangles.** Each outline with its holes is cut into triangles by its ears.

**Prop in KovaaKs.** One brush called `DefaultNoCollision` with a section for each colour in `procedural` (C-053). Each
section names a surface of `materialSets`, of which a map has eight: two groups with a wall, a ground, a ceiling and a ramp.
A third group made the game crash, so none is ever added.
- A colour takes a surface that has just this flat colour already, or one that no visible brush uses, which gets the material
  `MI_WA_PureColor` with the colour as its tint. A surface that something else uses never changes.
- Of 1,073 maps, 957 leave 4 or 5 surfaces free, 49 more, and 67 fewer, 25 of these none. The dialog says how many colours
  there is room for.
- The game picks the place in a texture by the place in the map and not by the mesh **[confirmed in the game]**, so a texture
  cannot serve as a palette for more colours.
- "Leave out hidden faces" is on if the player cannot move. Then only the front is written, which faces the player. Without
  it, the shape has a thickness, a back and sides, which takes about six times as many vertices.
- The mesh is as long as a cube of the game and the brush stretches it, like the cut cubes of the game (C-053).
- The numbers of a mesh are written in few lines and with four decimals, because a large file makes each restart of a run
  hitch. 3,000 vertices take about 0.3 MB. Files with 5 MB still start well **[read in the notes of Flow Fix]**.

**Photos.** KovaaKs only. "Made of" says whether a prop is made of flat areas, as above, or of shades. Shades are for photos and
everything else with soft colours. The page finds the triangles in the background, and shows the best picture so far.
- **Light.** A surface has one tint, but the light of the game makes it darker or brighter for each corner by the direction that
  this corner faces in the file (`normal`). The corners of a triangle can differ, and the game blends between them. So each
  tint has all of its shades. This needs `FullBright` 0 **[confirmed in the game]**.
- **What a shade looks like** was measured in seven pictures of the game with 317,000 points: the light for each angle up to the sun, which is
  bluish where it is dark, and a curve that makes dark colours darker and bright ones softer. On average, it is 2 to 3 of 255 steps
  off, and up to 14 for the strongest colours. The direction of the sun was the same in all of them. It was only measured for a picture
  that faces one way and is under the open sky, and is inferred for others.
- **Tints.** As many as the map has free surfaces, at most 7. Those are chosen that come closest to the picture alone or mixed in pairs.
- **Triangles.** Each has one tint and a shade at each corner. The first ones cover the whole picture, and each new vertex goes to the worst
  place of the worst triangle. So parts with details get many, and plain ones few. Corners at the same place with the same tint and
  about the same shade are one vertex.
- **Dots.** A smooth area whose colour is between two tints gets small triangles of the second one, just before the first. Those of a photo
  are as bright as what is around them. The page tries different shares of vertices for them, two ways to place them and several
  sizes.
- **Genetic search.** Several versions of the picture live at the same time, one for each core of the processor that can be spared. A new one takes a part of the picture from
  one parent and the rest from another. Then it loses the vertices that matter least and gets new ones where it is furthest off, and its vertices move and
  its edges flip at random as long as that helps. The worst version makes room for it. The tints are found in the same way.
  The first picture comes without it, after some seconds, and can be added at once. "Enhance" starts the search, which shows each better
  picture as soon as it is there. It goes on until "Stop", or until the picture has hardly become better for about half a minute. Closing the
  dialog stops it too, and "Edit shape" goes on from there until the page is loaded again.
- **Score.** How far the picture is off as somebody sees it from a normal distance, and a fourth of how far it is off close by. The best picture so far
  is the one that is used, so the search never makes it worse.
- **Vertices.** Any number, 50,000 at first, with a slider for usual numbers. For a photo of a lake, twice as many made hardly any difference from a normal
  distance. The dialog says how large the file gets, about 80 bytes for each vertex. Meshes with 700,000 vertices ran as fast as
  the game allows, but a file of 50 MB took long to load **[confirmed in the game]**. The program takes at
  most 64 MB of changes at once, about 1.4 million vertices, and the page says so if there are more.
- The 3D pictures of the app show one shade for each triangle, so a photo is rougher there than in the game.
- A photo is one item of the map, always without its background cut out and only with a front, and nothing of it can be moved by accident.
- If somebody turns it, the light falls on it in another way. "Edit shape" and "Apply" make it right again.
- A theme replaces its surfaces like all others.
- KovaaKs can blend no surfaces: all of its about 120 materials for them are opaque **[read in the files]**. So layers of red, green and blue
  cannot make other colours.
- For everything that moves and for Aimbeast, a photo is one thin box as large as its rectangle (C-053). Aimbeast gives blocks no colours, so
  it is only a blank panel there. The dialog says so.

**Text labels.** KovaaKs only. The third choice of "Made of", and the only one if a map has no free surface. A theme replaces the
surfaces of a map, but not its labels **[confirmed in the game]**, so such a picture keeps its colours.
- **Labels.** Any number up to 10,000, 1,000 at first, with a slider from 100. Many of them slow the game down a lot, and the dialog says
  so: 2,366 labels ran with about 375 frames in each second where 440 were usual, and tests with 7,000 to 14,000 went down to
  25 **[confirmed in the game, on one computer]**.
- **Signs.** A cell is the sign `|` of a `TextLabel`. The sign only fills 40 percent of its width and 69 percent of its line, so a
  label has every third column and every second row of a block, and six labels fill all of them. `FontSize` is 13 times the
  length of a cell, and the label is stretched up until two rows are as high as one line. A label has at most 20 × 20 signs, because the game cuts
  a text after about 480 characters with the spaces **[confirmed in the game]**.
- **Sizes.** The smallest cells are those of the picture, with about 650,000 of them, or 160,000 for few labels. Those of each next size are
  about twice as long, so that the signs of all sizes end exactly at the edges of the picture. So one large label fills an even area, and small ones are left for details.
- **Which labels.** Each new label is the one that brings the picture closest: the size, the place, the colour, and only the signs that
  help. It covers what is behind it. With 3,000 labels,
  three test pictures came about as close as with 7,600 to 13,700 labels of one size.
- **"Enhance"** works as for photos. A new version takes one side of a line from one parent and the other side from another one. Then the labels that matter least
  go away, the others get the mean colour of what is still seen of them, and new ones are placed.
- **Depth.** A label is 0.1 cm before those that it covers, or less if all of them would be deeper than 10 cm. Overlapping signs of
  two colours at one depth flicker.
- `TextColor` has the linear value of the colour, not the one of sRGB **[confirmed in the game]**.
- All labels of a picture have the same number as `group`, which is how the editor of the game saves a group. AimPort shows labels
  that follow each other with the same number as one item. It moves, turns, grows, is duplicated and goes away as a whole,
  and a duplicate gets a number of its own.
- The editor of the game moves such a group, but cannot resize it: each label grows about its own middle and stays where it was
  **[confirmed in the game]**. AimPort places all of them anew.
- In a map with a scale, the labels grow with everything else (inferred).
- Aimbeast has no labels, so the conversion leaves them out and says so.

**Prop in Aimbeast.** It has no meshes and no colours for blocks. The conversion builds a flat shape from thin blocks
(C-053), and one with a thickness from a box around each of its parts (C-060) or, with at most 32 corners, as one body around
all of them, which is much coarser. An Aimbeast original
cannot get a prop yet, but a path and spawn points.

**Path.** The longest outline, or the longest line if an SVG only has lines. Around text, the bot goes along the outer edge of
one letter after the other, each time to the nearest one that is left. An outline is a round. The bot goes along a line that
ends somewhere else than it begins and the same way back, or straight back to the start if "Goes round" is on. "Draw the line"
adds a strip of 6 cm as a prop, which takes a colour, so only in KovaaKs. The rules for paths above hold for it.

**A path over a prop.** "A bot follows it" adds such a path to a prop. It is in front of the prop by the radius of the largest
bot, and a prop on the ground is raised by as much, so that the bot does not get stuck. Moving the prop does not move its path, but
"Edit shape" lays it over the prop again.

**Spawn points.** On a grid of triangles, which gives each point the same distance to its neighbours, with at least the
distance that was asked for. In KovaaKs, they take over everything else from the first spawn point of the bots, such as its
team and its characters. In Aimbeast, they belong to the group of the first bot.
KovaaKs puts a bot above its spawn point (C-018), so the points are as much lower and the middle of the first bot is in the shape.
"Instead of the old ones" is on at first, because many maps have hundreds of old ones, so that a bot would hardly ever appear in the
shape. It takes those out of the map that are for the same characters, or in Aimbeast for the same group, or all of them if the bots use
them in their order. One that the player uses too is only for the player then. Those for other bots stay. "Undo" brings the
old ones back, and so does "Edit shape" if it becomes something else.

**Delete.** A shape goes away with its path, and the bot gets its old movement back. What it was copied to stays.

**Edit shape.** The change of a shape keeps the settings of the dialog, with the picture at the size of the raster, the SVG or the
text. The new shape stays where the old one was moved, as large in proportion and turned as much. All that the old one had put into the map goes away
first: its mesh, its path and its spawn points, but not what was duplicated from it. The bot of a path gets its old character and movement
back before it gets new ones. All of it is one step for "Undo".

**In the file.** A `.sce` keeps the settings of each shape as a line `// AimPort shape …` in the first `[Character Profile]`. KovaaKs
writes comments of its own there and skips all lines without `=` (docs/kovaaks-sce-format.md), so the line has none. It has the
picture only with the colours of the shape, which keeps it small. The one of a photo is compressed instead (see "The frame"). A shape from before there were numbers of vertices has a
detail in percent instead, and gets the number that this stood for. It names its mesh by its position and its count of corners. If the
editor of KovaaKs saves the scenario, the line may get lost, and the mesh is then like one of another tool.

**Bring here.** It moves the chosen shape to the block at which the middle of the upper picture looks, and turns it as if it was imported
there. It keeps its settings, its width and its share of height. Its path and its spawn points move with it. A mesh of another tool only
moves and keeps its turn. A path that was already in the file stays, as for "Edit shape".

**List.** "Shapes" has every mesh of the settings above, and every other one with more corners than a cut cube of the game. A click chooses it. Only
those with settings can be edited, all others can be moved, duplicated and removed.

**The frame.** A shape has a width and a height, and the picture lies in this frame. At first, the frame is as large as the picture, or
as what is left of it without its background.

- **Zoom and move.** Dragging the picture in the dialog moves it, and the wheel makes it larger or smaller where the mouse is. There is also
  a slider. With the keyboard, the arrow keys move it, and plus and minus zoom. Meanwhile the picture is shown as it is in the file, darker
  outside of the frame. What is made of it follows when somebody lets go.
- **100%** fills the frame. "Whole picture" and "Fill the frame" go there at once. A picture that is larger than the frame always
  fills it, and a smaller one stays inside.
- **Width and height** keep their ratio, so that changing one changes the other. The button with the chain lets go of that: then the frame
  gets another shape, and the picture in it is cut and never stretched.
- **What is empty** stays empty: if the picture does not fill the frame, nothing is there. A photo gets no edge of another colour.
- **A wall** that is replaced is the frame, so there are no fields for its size. A picture without holes fills it at first, and all others
  are shown as a whole.
- A path that follows the lines of an SVG has no frame, because a cut line is no way. It only has a width.
- **Later.** "Edit shape" still knows the whole picture and its place. That of a photo then has at most 1024 pixels on its longer
  side, or 2048 if it is zoomed in. After saving and opening the scenario again, a shape of flat colours only knows what was in its frame.
  A shape from before there were frames keeps its size. If it was larger than its wall, "Edit shape" cuts it there.

**Replace with a shape.** For each visible block of a JSON map with a side that the player sees. The shape faces the same way as this side, with its front where that was.
The side is its frame, and "Stretch it over the wall" gives the whole picture exactly the size of the side instead. The
block becomes invisible: `Clip` stops bodies, and a copy of it as `WeaponClip` stops shots (C-024). So everything plays as before.
A block that stops nothing goes away.

**Limits.**
- Spawn points: a bot that does not fly falls to the ground after it has appeared, so nobody sees the shape in the air. If the player
  and the bots are in the same team, they share their spawn points, and the old ones cannot go.
- Edit shape: a path that was already in the file when the copy was opened stays, because it cannot be told from others.
- KovaaKs reads no pictures of its own, so a photo becomes triangles. Colours that change everywhere, such as a rainbow, show dots close by.
- A browser has room to remember about 100,000 vertices of a copy that is not saved. The page says so if there are more.
- The theme of a player replaces the materials of every map, and so the colours of a shape **[confirmed in the game]**. Nothing
  in a scenario can turn it off. Text labels keep their colours.
- Maps in the old format of Reflex have no meshes, so there it can only be spawn points until somebody updates the map (see "Old maps").
- The pictures show the mesh in its colours, but also from behind, where the game shows nothing if it only has a front.
- An SVG with scripts or with pictures from elsewhere is drawn without them. Its lines only count as lines if nothing in it is
  filled, and its fills are only known from attributes, not from its style sheets.
- A picture of at most 48 pixels counts as pixel art and keeps its steps. All others are smoothed.
- Aimbeast gets about one block for every two triangles of a shape and none of its colours, so a detailed one makes a heavy
  map there.

A length in the panel is in centimetres as they are in the pictures. A block grows and turns about its middle, although the game
has its pivot elsewhere. What both games call a turn is a roll, a pitch and a yaw in degrees.

## Old maps

About four in ten installed scenarios of KovaaKs have a map in the old text format of Reflex. Such a map only has blocks with
corners, spawn points and markers, so nobody can add shapes, photos, text labels, waypoints or round blocks to it, or hide a
block behind a shape. "Update this map" gives the copy a map in the format of now.

- **Where.** The panels "Map" and "Spawns and shapes" and the dialog "Import a shape" have the button as long as the copy has an old map. Until somebody
  presses it, the map stays as it is, and what an old map can have still works: moving and copying items, and adding cubes, invisible walls and
  spawn points.
- **One change.** "Undo" takes it back like all others, and the original never changes. Shapes with spawn points that were
  there before can still be changed.
- **What it does.** The same that KovaaKs does each time it loads an old map (C-093, **[read in the code]**). A block that is a box
  becomes a cube, and any other one a cut cube. Spawn points keep their place, their turn, their teams and their path, and markers become waypoints with
  the same name. `MapName` ends in `.json` then.
- **What goes away** are the materials, the colours, the sky, the lights and the cameras for spectators. KovaaKs reads none of them,
  so the scenario looks the same without them (inferred).
- **Size.** The file gets larger, because the new format needs more words. All 814 installed old maps together would grow from 114 MB to
  569 MB, and the largest one to 11 MB.
- **Checked** with these 814 maps, without the game: all 26,166 blocks are where they were to within 0.3 mm, and all 447,807 spawn points
  have the same place, direction and teams, and the 242 with a path have the same one. In the game itself it was not tried yet.
- **A path** from "Export" needs the format of now, so its copy gets the update with it, as one change together with the path. The dialog says so.
- **Limits.** Jump pads and teleporters of an old map cannot be updated, so the page refuses the update then. No installed map has any.
  272 spawn points of two maps are tilted up or down, and lose that. Bots stand upright anyway.

## Description and tags

The panel "Description" has what the file of the copy says about itself. None of it changes how the scenario plays.

| | KovaaKs | Aimbeast |
|---|---|---|
| Description | `Description`, with `[nl]` for a new line | none in the file |
| Type of aim | `AimTypeTag` and `AimSubTypeTag` | `ScenarioType` |
| Difficulty | `DifficultyTag`, 1 to 5 | `Difficulty` |
| Search tags | `SearchTags`, with commas between them | none in the file |

- The choices are those that the installed scenarios have (inferred). Another value of a file stays, and is a choice of its own.
- Old KovaaKs files lack some of these lines. A change adds the line where the game writes it.
- **Write it from the scenario** puts a new text in place of the description, in a few plain sentences: the kind of aim, how many targets there
  are, how far away, how wide and how fast, how long hits need, the time, and the points. If points are for neither kills nor hits,
  the highest possible score stands there instead. It is one change like all others, so "Undo" brings the old text back.
  The numbers come from the copy as it is played for the pictures, and from what "Similar" knows about it (docs/app.md).
- **The kind of aim** in that text is worked out: clicking if hits kill within 0.12 s, switching if they kill within 0.5 s or if several targets
  die within 0.8 s, and tracking otherwise. Clicking is static if the targets move by less than 1° a second. This agreed with the type that
  the creators chose in 1,291 of 1,357 installed scenarios (95%). The type in the file only changes if somebody chooses another one.
- **Aimbeast:** the text can be written, changed and copied, for example for the page of the scenario in the workshop. It is not saved, and gone
  after somebody leaves the copy.
- **Suggested tags** are those that at least a tenth of the scenarios like the copy has. These are the 40 closest ones with tags, if they are
  at least 40% alike. They only come on a click, because the program may have to look at all
  scenarios first. Many tags are names of creators or of their series, so only words about aiming and names of games are suggested. The version for the browser suggests none,
  because it knows no other scenarios.

## Limits

- Zones, such as launch pads, teleporters and blocks that hurt, can only be duplicated. In KovaaKs, a new kind of bot needs its own section,
  and an old map only takes cubes, invisible walls and spawn points until it is updated.
- Paths: an old map takes no waypoints before its update. If the scenario has the same bot several times, all of
  them follow the path from the same place.
- An old map has corners and no turns. A block that was turned there shows a turn of 0 again, with the box around its corners.
- Two settings that must fit together are not checked. The simulation shows what comes out.
- The limits of the simulation are those of docs/app.md.
- Spawns and shapes: a saved copy only has the points. Their shape is still there after "Edit a copy" of the original, where the changes are
  remembered, but not after opening the saved copy itself. A bot that does not fly falls down from spawn
  points in the air.
- Aimbeast: taking a path away also gives the bot and the scenario their old settings back, except those that somebody has changed since then. A path that became a track of
  launch pads is not read back as a path, so a conversion to KovaaKs only has what C-041 makes of launch pads. If several bots of a
  path are there at once, they appear at the same place. A weapon that pushes bots pushes this one off its track.
- Aimbeast: recorded movements and the size of the box that keeps spawn points free cannot be changed. Settings and lists that a file lacks,
  because an older version of the game wrote it, are not in the panel. Teleporters cannot be deleted, because others count on their numbers.
- Aimbeast: events name bots by their number in the list, and these numbers stay as they are when a bot before them is removed. Of
  all events, the simulation and the conversion only know points that every miss takes, and the report names the others. No known file has a recoil pattern with points, so nobody has seen the game
  load one (C-058).
- A change that the server refuses is taken back. Names of files or bots that do not exist are not refused, but the report says that they
  are missing.
- Somebody who changes the original afterwards may find that the remembered changes no longer fit. The page says so and keeps them until
  they are thrown away.
- The pictures show the marks of at most 400 spawn points.
