// Compares what scenarios look like (docs/app.md, "Similar").

import type { Traits } from './data';

/** Most seconds of hits that count. A target that never dies has them too. */
const LONGEST = 10;

/** The words for sizes. */
const LARGE = ['large', 'larger', 'smaller'];

/** The words for speeds. */
const FAST = ['fast', 'faster', 'slower'];

/** Something that somebody can compare. */
export type Aspect = 'size' | 'count' | 'area' | 'movement' | 'distance' | 'scoring';

/** The names of what somebody can compare. */
export const ASPECTS: { aspect: Aspect; name: string }[] = [
  { aspect: 'size', name: 'Target size' },
  { aspect: 'count', name: 'Number' },
  { aspect: 'area', name: 'Area' },
  { aspect: 'movement', name: 'Movement' },
  { aspect: 'distance', name: 'Distance' },
  { aspect: 'scoring', name: 'Scoring' },
];

/** What is compared at first. */
export const USUAL: ReadonlySet<Aspect> = new Set<Aspect>([
  'size',
  'count',
  'area',
  'movement',
  'distance',
]);

/** How alike two scenarios are, in one thing or in all of them. */
export interface Likeness {
  /** From 0 to 1. */
  closeness: number;
  /** What is different about the other one. */
  text: string;
}

/** Returns the smaller number divided by the larger one, with some more for both. */
const ratio = (one: number, other: number, more = 0): number =>
  Math.max(one, other) + more > 0
    ? (Math.min(one, other) + more) / (Math.max(one, other) + more)
    : 1;

/** Returns the seconds of hits that count. */
const patience = ({ kill_time: time }: Traits): number => Math.min(time ?? LONGEST, LONGEST);

/** Writes a number, with a digit after the point if it is small. */
const plain = (value: number): string => value.toFixed(value < 10 ? 1 : 0).replace('.0', '');

/** Says how much larger or smaller something is, with words such as large, larger and smaller. */
function change(from: number, to: number, [large, larger, smaller]: string[]): string {
  const share = from > 0 ? to / from : 1;
  if (share >= 2) return `${plain(share)} times as ${large}`;
  return `${Math.round(Math.abs(share - 1) * 100)}% ${share >= 1 ? larger : smaller}`;
}

/** Writes how many targets there are. */
function targets(count: number): string {
  const text = plain(count);
  return `${text} ${text === '1' ? 'target' : 'targets'}`;
}

/** Compares how targets move. */
function moving(from: Traits, to: Traits): Likeness {
  const speeds = ratio(from.speed, to.speed, 5);
  const turns = Math.sqrt(ratio(from.turns, to.turns, 1));
  const says = () => {
    if (speeds > turns) return to.turns > from.turns ? 'turns more often' : 'turns less often';
    if (from.speed < 1) return 'targets move';
    return to.speed < 1 ? 'targets stand still' : change(from.speed, to.speed, FAST);
  };
  return { closeness: speeds * turns, text: says() };
}

/** Compares one thing about two scenarios. */
const COMPARE: Record<Aspect, (from: Traits, to: Traits) => Likeness> = {
  size: (from, to) => ({
    closeness: ratio(from.size, to.size),
    text: `targets ${change(from.size, to.size, LARGE)}`,
  }),
  count: (from, to) => ({
    closeness: Math.sqrt(ratio(from.count, to.count)),
    text: targets(to.count),
  }),
  area: (from, to) => ({
    closeness: Math.sqrt(ratio(from.area, to.area, 2)),
    text: to.area > from.area ? 'targets farther apart' : 'targets closer together',
  }),
  movement: moving,
  distance: (from, to) => ({
    closeness: ratio(from.distance, to.distance) ** 0.25,
    text: `${to.distance.toFixed(0)} m away instead of ${from.distance.toFixed(0)} m`,
  }),
  scoring: ({ kept: mine }, { kept: theirs }) => ({
    closeness: 1 - Math.abs((mine ?? 1) - (theirs ?? 1)),
    text: (theirs ?? 1) < (mine ?? 1) ? 'misses cost more' : 'misses cost less',
  }),
};

/** Says how alike two scenarios are, and names the two largest differences. */
export function liken(from: Traits, to: Traits, aspects: ReadonlySet<Aspect>): Likeness {
  const sooner = patience(to) < patience(from);
  const parts = [...aspects].map((aspect) => COMPARE[aspect](from, to));
  parts.push({
    closeness: ratio(patience(from), patience(to), 0.3),
    text: sooner ? 'targets die sooner' : 'targets last longer',
  });
  const closeness = parts.reduce((all, part) => all * part.closeness, 1);
  const far = parts.filter((part) => part.closeness < 0.985);
  const texts = far.toSorted((a, b) => a.closeness - b.closeness).map(({ text }) => text);
  const [first = 'looks the same', second] = texts;
  const more = first.includes('targets') ? second?.replace(/^targets /, '') : second;
  const text = more ? `${first}, ${more}` : first;
  return { closeness, text: text[0].toUpperCase() + text.slice(1) };
}
