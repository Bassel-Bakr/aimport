// What the server sends and takes (apps/desktop/src/app.rs, core/simulation/src/scene.rs, core/support/src/draft.rs).

import type { Vec3 } from './vectors';

/** A scenario in the list. */
export interface Line {
  /** Its number, which the server needs for everything. */
  id: number;
  /** Its name. */
  name: string;
  /** The name of its game. */
  game: string;
  /** Whether it comes from the workshop. */
  is_shared: boolean;
}

/** What a wall, a piece of scenery or a zone is. */
export type ThingKind = 'wall' | 'scenery' | 'glass' | 'clip' | 'shots' | 'hurt' | 'move' | 'throw';

/** Something in the map. */
export interface Thing {
  /** What it is. */
  kind: ThingKind;
  /** Its flat sides, each with its corners. */
  sides: Vec3[][];
  /** Its red, green and blue from 0 to 255, if they are known. */
  colour?: Vec3;
}

/** What flies out of a weapon. */
export interface Projectile {
  /** Its speed. */
  speed: number;
  /** The speed down that it gains in a second. */
  gravity: number;
  /** Its radius. */
  radius: number;
  /** The radius of its explosion when it hits a bot, or 0. */
  blast: number;
}

/** The weapon of the player. */
export interface Arms {
  /** Its name. */
  name: string;
  /** Damage to the body and to the head. */
  damage: [number, number];
  /** Bullets of a shot. */
  bullets: number;
  /** Seconds between two shots. */
  interval: number;
  /** Whether it goes on while the button is held. */
  is_automatic: boolean;
  /** Most degrees beside the crosshair. */
  spread: number;
  /** How far it reaches, if there is a limit. */
  reach: number | null;
  /** What it shoots, if a shot does not hit at once. */
  projectile: Projectile | null;
}

/** A kind of bot. */
export interface Cast {
  /** Its name. */
  name: string;
  /** Its shape. */
  shape: 'sphere' | 'cylinder' | 'box';
  /** Half its width. */
  radius: number;
  /** Its height. */
  height: number;
  /** Radius of its head, and the height of it above the middle. */
  head: [number, number] | null;
  /** Whether it only helps others, and nobody should shoot it. */
  is_helper: boolean;
  /** Its health. */
  health: number;
  /** Whether nothing hurts it. */
  is_invincible: boolean;
  /** Whether only hits of the head count. */
  only_headshots: boolean;
  /** Whether it waits for the first hit. */
  waits: boolean;
}

/** How wide and how high something is, as multiples of what it usually is. */
export type Size = [number, number];

/** A version of a scenario, as it plays. */
export interface Scene {
  /** What stands in the map. */
  solids: Thing[];
  /** Zones that do something. */
  zones: Thing[];
  /** Eyes of the player. */
  eyes: Vec3;
  /** Where the player looks. */
  ahead: Vec3;
  /** All kinds of bots. */
  bots: Cast[];
  /** The weapon. */
  arms: Arms | null;
  /** Seconds until the end. */
  time_limit: number | null;
  /** Kills until the end. */
  kill_limit: number | null;
  /** Moments in a second. */
  rate: number;
  /** For each place of a bot, six numbers for each moment: the kind or a negative number, the point, and the size. */
  tracks: number[][];
  /** The eyes of the player, three numbers for each moment, if the scenario moves the player. */
  player: number[];
  /** Whether the player always stays at the same place. */
  is_fixed: boolean;
  /** What the points of a run come to, if that is known. */
  score: Score | null;
}

/** What the points of a scenario come to. */
export interface Score {
  /** The highest possible score and the seconds that it takes, if there is one. */
  best: { points: number; time: number } | null;
  /** What sets its limit, and what is worth knowing. */
  facts: Fact[];
  /** What runs give. */
  table: ScoreTable;
  /** How the points treat two players, if somebody clicks. */
  duel: Duel | null;
}

/** Something about the points. */
export interface Fact {
  /** Whether it limits the highest score, does not, follows from the rules, or is left out of the numbers. */
  kind: 'limit' | 'free' | 'rule' | 'missing';
  /** A sentence about it. */
  text: string;
}

/** What runs give. */
export interface ScoreTable {
  /** What tells the rows apart. */
  label: string;
  /** The names of the columns, or nothing for a single one. */
  columns: string[];
  /** The rows, with the points in each column, or nothing where a run is not possible. */
  rows: { name: string; points: (number | null)[] }[];
  /** The seconds of such a run. */
  time: number;
}

/** Two players who are good at different things. */
export interface Duel {
  /** The one with more kills. */
  fast: Rival;
  /** The one with fewer misses. */
  careful: Rival;
  /** What a miss has to cost so that both get the same, if there is such a number. */
  level: number | null;
  /** The same if the accuracy multiplied nothing. */
  balanced: number | null;
}

/** One of two players. */
export interface Rival {
  /** The kills in a second. */
  rate: number;
  /** The accuracy in percent. */
  accuracy: number;
  /** The points. */
  points: number;
}

/** Something that can be moved in the map of a copy. */
export interface Item {
  /** Its number, which can change with each change. */
  id: string;
  /** What it is. */
  kind: 'block' | 'mark' | 'spawn' | 'zone';
  /** Its name. */
  name: string;
  /** Its middle. */
  middle: Vec3;
  /** Its size along its own axes. */
  size: Vec3;
  /** Its turn in degrees: roll, pitch and yaw. */
  turn: Vec3;
  /** Its own axes. */
  axes: [Vec3, Vec3, Vec3];
  /** Whether its size can change. */
  can_size: boolean;
  /** Whether nobody sees it in the game. */
  is_hidden: boolean;
  /** Whether a shape can take its place. */
  can_hide: boolean;
  /** The position of the change that put it into the map, if that was a shape, a path or spawn points. */
  change: number | null;
  /** What it is made of, if somebody has made its mesh. */
  mesh: Mesh | null;
}

/** A mesh that is not one of the game. */
export interface Mesh {
  /** Count of its corners. */
  corners: number;
  /** Count of its text labels, if it is made of them. */
  labels: number;
  /** Its flat colours, as red, green and blue with two hexadecimal digits each. */
  colours: string[];
  /** The settings that it was made with. */
  note: string | null;
}

/** A setting. */
export interface Field {
  /** Its name in the file. */
  key: string;
  /** Its value as text. */
  value: string;
  /** What it takes. A whole number is one that the file has without a point. */
  kind: 'number' | 'whole' | 'switch' | 'text';
  /** What it means, for the usual ones. */
  label: string | null;
  /** The unit of its value. */
  unit: string;
  /** What can be chosen, or nothing if everything goes. */
  options: string[];
}

/** One of the things in a list. */
export interface Entry {
  /** Its name. */
  name: string;
  /** Its settings. */
  fields: Field[];
  /** Lists in it. */
  lists: List[];
}

/** A list of things with settings. */
export interface List {
  /** Its name in the file. */
  key: string;
  /** What it is called. */
  label: string;
  /** Whether things can be added and removed. */
  can_grow: boolean;
  /** What is in it. */
  entries: Entry[];
}

/** What a group of settings is about. */
export type GroupKind = 'scenario' | 'player' | 'weapon' | 'bot' | 'movement' | 'other';

/** Settings that belong together. */
export interface Group {
  /** Its name for the server. */
  id: string;
  /** What it is about. */
  kind: GroupKind;
  /** Its name. */
  name: string;
  /** Whether the scenario uses it. */
  is_used: boolean;
  /** Its settings. */
  fields: Field[];
  /** Its lists. */
  lists: List[];
}

/** Something that can be added to the map. */
export interface Kind {
  /** Its name for the server. */
  id: string;
  /** What it is called. */
  name: string;
}

/** Everything that can be changed in a copy. */
export interface Sheet {
  /** The settings. */
  groups: Group[];
  /** What is in the map. */
  items: Item[];
  /** What can be added to the map. */
  kinds: Kind[];
  /** How many colours of shapes the map still has room for, or nothing if it cannot have shapes. */
  colours: number | null;
  /** What the light makes of a colour there, if that is known. */
  light: Light | null;
  /** Whether its bots can follow paths. */
  has_paths: boolean;
  /** Whether its map is in an old format that has no room for shapes and paths, so that somebody can update it. */
  is_old: boolean;
  /** The names of the bots that are too high to fly along a path, so that they walk along it. */
  walkers: string[];
  /** The settings that decide about the points. */
  dials: Dial[];
  /** What it says about itself. */
  about: About;
}

/** What the light of a game makes of a colour. The light of a tint is multiplied by a shade, goes through `mix`, and then a
 * sum s becomes top · sᵖ / (sᵖ + 1), where p is the power. */
export interface Light {
  /** Degrees from one shade to the next. */
  step: number;
  /** Red, green and blue of the light at a corner that faces down, and then further and further up to the sun. */
  shades: Vec3[];
  /** How much red, green and blue of the light each of the three gets. */
  mix: [Vec3, Vec3, Vec3];
  /** How much stronger differences get. */
  power: number;
  /** The brightest value. */
  top: number;
}

/** What a scenario says about itself in its file, which changes nothing in the game. */
export interface About {
  /** The group with all of these settings. */
  group: string;
  /** The name of the description, and what stands for a new line in it, if the file has one. */
  text: [string, string] | null;
  /** What somebody can choose. */
  picks: Pick[];
  /** The name of the tags for a search, which have commas between them, if the file has any. */
  tags: string | null;
  /** Whether a change can add those that a file lacks. */
  can_add: boolean;
}

/** Something that a scenario says about itself by one of a few values. */
export interface Pick {
  /** Its name in the file. */
  key: string;
  /** Its plain name. */
  label: string;
  /** Its values, for each value of the one before it, or for all of them if that is empty. */
  options: [string, string[]][];
}

/** A setting that decides about the points. */
export interface Dial {
  /** What it is: the points for a kill or for a hit, what a miss costs, or whether the accuracy multiplies the score. */
  what: 'kill' | 'hit' | 'miss' | 'accuracy';
  /** Its group. */
  group: string;
  /** Its name in the file. */
  key: string;
  /** Its values while it does nothing and while it does something, if it is no number. */
  states: [string, string] | null;
}

/** A scenario and its conversion. */
export interface Pair {
  /** The names of both games, also without a conversion. */
  games: [string, string];
  /** The name of each version. There is only one without a conversion. */
  names: string[];
  /** How each version plays. */
  scenes: Scene[];
  /** The report of the conversion. */
  report: string;
  /** Whether recordings bring the conversion closer. */
  can_record: boolean;
  /** What can be changed, if it is a copy. */
  sheet?: Sheet;
}

/** What a scenario looks like to the player. All angles are in degrees. */
export interface Traits {
  /** The angle that a target covers from side to side. */
  size: number;
  /** How many targets are there at the same time. */
  count: number;
  /** The angle around the middle of all targets that most of them stay within. */
  area: number;
  /** The angle by which targets move in a second. */
  speed: number;
  /** How often a target turns around in a second. */
  turns: number;
  /** Metres from the player to the targets. */
  distance: number;
  /** Seconds of hits until a target dies, if they die and that is known. */
  kill_time: number | null;
  /** The share of the points that is left with 80% accuracy, if that is known. */
  kept: number | null;
}

/** What a scenario in the list looks like. */
export interface Like {
  /** Its number. */
  id: number;
  /** What it looks like. */
  traits: Traits;
  /** Its tags for a search. */
  tags: string[];
}

/** What something is a copy of: an item, something new of a kind, or what the change at a position has copied. */
export type Model = { item: string } | { kind: string } | { change: number };

/** A change of a copy. */
export type Change =
  | { do: 'set'; group: string; key: string; value: string }
  | { do: 'grow'; group: string; list: string }
  | { do: 'shrink'; group: string; list: string; index: number }
  | { do: 'add'; kind: string; middle: Vec3 }
  | { do: 'place'; item: string; middle: Vec3; size: Vec3; turn: Vec3 }
  | { do: 'copy'; item: string }
  | { do: 'remove'; item: string }
  | { do: 'copies'; of: Model; places: [Vec3, Vec3, Vec3][] }
  | { do: 'path'; bot: string; points: Vec3[]; speed: number }
  | { do: 'shape'; coats: Coat[]; place?: [Vec3, Vec3, Vec3]; note?: string }
  | { do: 'labels'; writing: Writing; note?: string }
  | { do: 'hide'; item: string }
  | { do: 'update' }
  | { do: 'drop'; change: number }
  | { do: 'spawns'; places: Vec3[]; is_only: boolean };

/** Text labels that belong together. */
export interface Writing {
  /** The labels. */
  labels: Label[];
  /** Their roll, pitch and yaw in degrees. */
  turn: Vec3;
}

/** A text in the map. */
export interface Label {
  /** Its colour, as red, green and blue with two hexadecimal digits each. */
  colour: string;
  /** Its text. */
  text: string;
  /** The size of its letters in centimetres. */
  size: number;
  /** How many times as high as usual these are. */
  tall: number;
  /** Its middle. */
  middle: Vec3;
}

/** The part of a shape with one colour. */
export interface Coat {
  /** Its colour, as red, green and blue with two hexadecimal digits each. */
  colour: string;
  /** Its corners. */
  corners: Vec3[];
  /** Its triangles, as the numbers of three corners, counterclockwise for who sees them. */
  triangles: [number, number, number][];
  /** The angle of the light at each corner in degrees, if the light makes its shades. */
  light?: number[];
}

/** What the server needs to make a copy. */
export interface Plan {
  /** Its name. */
  name: string;
  /** All changes in their order. */
  changes: Change[];
}

/** Something that the page sends. */
export interface Post {
  /** The content, if there is any. */
  content?: string | ArrayBuffer;
}

/** What came back. */
export interface Answer {
  /** The data. */
  data: unknown;
  /** A file to download. Only the browser version has any. */
  file?: Uint8Array<ArrayBuffer>;
}

/** What came of writing files. */
export interface Outcome {
  /** Files that were written. */
  written: string[];
  /** Files that are there already with something else in them, so nothing was written. */
  existing: string[];
  /** The folder with the old files, if any were replaced. */
  backup: string | null;
}

/** A path for a bot. */
export interface Course {
  /** The change that lets the bot follow it. */
  change: Change;
  /** How far in centimetres the bot of the copy is beside it at most. */
  beside: number;
  /** Whether the map is in an old format, so that it has to be updated first. */
  is_old: boolean;
}

/** The files of a movement that somebody could save. */
export interface Preview {
  /** Their names. */
  files: string[];
  /** What is different when a bot repeats the movement. */
  losses: string[];
}

/** A bot at a moment of a run. */
export interface Living {
  /** Its number, which no other bot of the run has. */
  number: number;
  /** Its kind. */
  kind: number;
  /** Where it is. */
  place: Vec3;
  /** How wide and how high it is, as multiples of what its kind is. */
  size: Size;
  /** Its health. */
  health: number;
}

/** A shot of a bot. */
export interface Shot {
  /** Where it began. */
  from: Vec3;
  /** Where it led. */
  to: Vec3;
}

/** Where everything is at a moment of a run. */
export interface Moment {
  /** Seconds since the start. */
  time: number;
  /** Eyes of the player. */
  eyes: Vec3 | null;
  /** The bot at each place, or nothing. */
  bots: (Living | null)[];
  /** How often the player has died. */
  deaths: number;
  /** The part of the player's health that is left. */
  health: number;
  /** What the bots have shot since the moment before. */
  shots: Shot[];
}

/** The begin of a run. */
export interface Begin {
  /** Its number. */
  number: number;
  /** The first moments. */
  moments: Moment[];
}
