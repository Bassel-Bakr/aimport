// Writes what a scenario is like, and finds tags for it (docs/builder.md, "Description and tags").

import type { Scene, Traits } from './data';
import { type Range, measure } from './measure';
import type { Knob } from './scoring';

/** Most seconds of hits that kill a target if somebody clicks. */
const CLICK = 0.12;

/** Most seconds of hits that kill a target if somebody switches between targets. */
const SWITCH = 0.5;

/** The same if there are several. */
const SWITCH_MANY = 0.8;

/** Fewest targets at once that are several. */
const MANY = 1.5;

/** The angle by which targets move at least in a second if they do not stand still. */
const STILL = 1;

/** Fewest turns in a second that are worth a word. */
const TURNS = 0.1;

/** How far a count can be from a whole number. */
const NEAR = 0.15;

/** How many similar scenarios count for tags. */
const NEIGHBOURS = 40;

/** The least closeness of a scenario that is similar enough for tags. */
const CLOSE = 0.4;

/** The least share of the similar scenarios that has a tag. */
const SHARE = 0.1;

/** Most tags that are suggested. */
const TAGS = 6;

/** Words about aiming, and names of games. All other tags can be names of creators. */
const WORDS = [
  'Clicking',
  'Tracking',
  'Target Switching',
  'Switching',
  'TS',
  'Click Timing',
  'Static',
  'Dynamic',
  'Smoothness',
  'Smooth',
  'Smooth Tracking',
  'Reactive',
  'Reactive Tracking',
  'Reactivity',
  'Precision',
  'Precise',
  'Control',
  'Mouse Control',
  'Flick',
  'Speed',
  'Evasive',
  'Movement',
  'Strafe',
  'Shimmy',
  'Centering',
  'Ground',
  'Air',
  'Aerial',
  'Jumping',
  'Bounce',
  'Linear',
  'Horizontal',
  'Vertical',
  'Diagonals',
  'Angles',
  'Small',
  'Micro',
  'Wide',
  'Fast',
  'Slow',
  'Midrange',
  'Close Range',
  'Long Range',
  'Arm',
  'Wrist',
  'Fingertip',
  'Pistol',
  'Shotgun',
  'Sniper',
  'LG',
  'Lightning Gun',
  'Projectile',
  'Tacfps',
  'Overwatch',
  'Fortnite',
  'Apex',
  'Apex Legends',
  'CS',
  'CSGO',
  'CS2',
  'Valorant',
  'R6',
  'Quake',
  'Battlefield',
  'Warzone',
];

/** Writes a number with at most one digit after the point, and two if it is small. */
function plain(value: number): string {
  const digits = Math.abs(value) >= 10 ? 0 : 1;
  return String(Number(value.toFixed(Math.abs(value) < 1 ? 2 : digits)));
}

/** Writes a number of something. */
const some = (value: number, one: string): string =>
  `${plain(value)} ${plain(value) === '1' ? one : `${one}s`}`;

/** Writes a range of metres. */
function metres([low, high]: Range): string {
  const [from, to] = [low, high].map(plain);
  return from === to ? `${from} m` : `${from} to ${to} m`;
}

/** Says what kind of aim a scenario is for. */
export function aimOf({ kill_time: time, count, speed }: Traits): string {
  if (time !== null && time < CLICK) return speed < STILL ? 'Static clicking' : 'Dynamic clicking';
  const isSwitch = time !== null && time < (count > MANY ? SWITCH_MANY : SWITCH);
  return isSwitch ? 'Target switching' : 'Tracking';
}

/** Says how many targets there are. */
function targets(count: number): string {
  const whole = Math.max(1, Math.round(count));
  if (whole === 1) return 'One target';
  return `${Math.abs(count - whole) < NEAR ? '' : 'About '}${whole} targets`;
}

/** Says what the targets are like. */
function look(scene: Scene, traits: Traits): string[] {
  const { far, wide, speed } = measure(scene);
  const isOne = Math.round(traits.count) <= 1;
  const it = isOne ? 'It' : 'They';
  const each = isOne ? '' : 'each ';
  const size = wide ? `, ${each}${metres(wide)} wide` : '';
  const turns =
    traits.turns >= TURNS
      ? ` and ${isOne ? 'turns' : 'turn'} around about every ${some(1 / traits.turns, 'second')}`
      : '';
  const time = traits.kill_time ?? 0;
  return [
    `${aimOf(traits)}.`,
    ...(far ? [`${targets(traits.count)} ${metres(far)} away${size}.`] : []),
    ...(speed !== null && traits.speed >= STILL
      ? [`${it} ${isOne ? 'moves' : 'move'} at about ${plain(speed)} m/s${turns}.`]
      : []),
    ...(time >= CLICK ? [`A target dies after ${some(time, 'second')} of hits.`] : []),
  ];
}

/** Says how long a run is and what gives points. */
function rules({ time_limit: time, kill_limit: kills, score }: Scene, knobs: Knob[]): string {
  const valueOf = (wanted: Knob['what']) => knobs.find(({ what }) => what === wanted)?.value ?? 0;
  const [kill, hit, miss] = [valueOf('kill'), valueOf('hit'), valueOf('miss')];
  const gains = [
    ...(kill ? [`${some(kill, 'point')} for a kill`] : []),
    ...(hit ? [`${some(hit, 'point')} for a hit`] : []),
  ];
  const parts = [
    time === null ? 'no time limit' : some(time, 'second'),
    ...(kills ? [`ends after ${some(kills, 'kill')}`] : []),
    ...gains,
    ...(!gains.length && score?.best ? [`at most ${some(score.best.points, 'point')}`] : []),
    ...(gains.length && miss > 0 ? [`${some(miss, 'point')} less for a miss`] : []),
    ...(valueOf('accuracy') ? ['the accuracy multiplies the score'] : []),
  ];
  const text = parts.join(', ');
  return `${text[0].toUpperCase()}${text.slice(1)}.`;
}

/** Describes a scenario in a few sentences. */
export function describe(scene: Scene, traits: Traits | null, knobs: Knob[]): string {
  const sentences = traits ? [look(scene, traits).join(' ')] : [];
  return [...sentences, rules(scene, knobs)].join('\n');
}

/** Splits the tags of a scenario. */
export const split = (tags: string): string[] =>
  tags
    .split(',')
    .map((tag) => tag.trim())
    .filter(Boolean);

/** Tells whether a list has a tag, in capital letters or not. */
export const has = (tags: string[], wanted: string): boolean =>
  tags.some((tag) => tag.toLowerCase() === wanted.toLowerCase());

/** Returns the words that similar scenarios have as tags and this one does not, with the most usual one first. */
export function suggest(own: string[], others: { closeness: number; tags: string[] }[]): string[] {
  const near = others
    .filter(({ closeness, tags }) => tags.length && closeness >= CLOSE)
    .slice(0, NEIGHBOURS);
  const all = near.reduce((sum, { closeness }) => sum + closeness, 0);
  const weigh = (word: string) =>
    near.reduce((sum, { closeness, tags }) => sum + (has(tags, word) ? closeness : 0), 0);
  const words = WORDS.filter((word) => !has(own, word)).map((word) => ({
    word,
    weight: weigh(word),
  }));
  const used = words.filter(({ weight }) => weight > 0 && weight >= all * SHARE);
  const best = used.toSorted((a, b) => b.weight - a.weight).slice(0, TAGS);
  return best.map(({ word }) => word);
}
