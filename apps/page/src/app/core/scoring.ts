// The settings of the points, and whom they favour.

import type { Change, Dial, Duel, Sheet } from './data';

/** Most of what a miss can cost on the slider, for each point that a kill or a hit gives. */
const REACH = 3;

/** A setting of the points with its value. */
export interface Knob extends Dial {
  /** Its value: a number, or 1 or 0 for one that is on or off. */
  value: number;
}

/** A ready-made way to give points. */
export interface Preset {
  /** Its name. */
  name: string;
  /** What a miss costs. */
  miss: number;
}

/** Finds the settings of the points in a copy. One with a value that the helper does not know is left out. */
export function knobs(sheet: Sheet): Knob[] {
  return sheet.dials.flatMap((dial) => {
    const fields = sheet.groups.find(({ id }) => id === dial.group)?.fields ?? [];
    const text = fields.find(({ key }) => key === dial.key)?.value;
    if (text === undefined) return [];
    const states = dial.states?.map((state) => state.toLowerCase());
    const value = states ? states.indexOf(text.toLowerCase()) : Number(text);
    return value < 0 && states ? [] : [{ ...dial, value }];
  });
}

/** Returns what gives points: those for a kill and a hit that are not 0, or both if none does. */
export function gains(all: Knob[]): Knob[] {
  const both = all.filter(({ what }) => what === 'kill' || what === 'hit');
  const used = both.filter(({ value }) => value !== 0);
  return used.length ? used : both;
}

/** Returns the change that gives a setting another value. */
export function turn({ group, key, states }: Knob, value: number): Change {
  return { do: 'set', group, key, value: states ? states[value] : String(value) };
}

/** Returns the ready-made ways, of which two need a cost that is fair to both players. */
export function presets(balanced: number | null): Preset[] {
  const speed = { name: 'Speed', miss: 0 };
  if (balanced === null) return [speed];
  const accuracy = Number((2 * balanced).toPrecision(3));
  return [speed, { name: 'Balanced', miss: balanced }, { name: 'Accuracy', miss: accuracy }];
}

/** Returns how far the slider for a miss goes, and its steps. */
export function scale(all: Knob[], most: number): { max: number; step: number } {
  const gain = Math.max(...gains(all).map(({ value }) => value), 0);
  const max = Math.max(gain * REACH, most) || 1;
  return { max, step: 10 ** Math.floor(Math.log10(max)) / 20 };
}

/** Says who gets more points, and what a miss would have to cost for both to get the same. */
export function verdict({ fast, careful, level }: Duel, miss: number): string {
  const lead = Math.round(Math.abs(fast.points - careful.points) * 10) / 10;
  if (!lead || level === miss) return 'Both get about the same.';
  const points = lead === 1 ? 'point' : 'points';
  const winner = fast.points > careful.points ? 'Speed' : 'Accuracy';
  const wins = `${winner} wins by ${lead.toLocaleString('en')} ${points}`;
  if (level === null) return `${wins}, whatever a miss costs.`;
  return `${wins}. If a miss cost ${level} ${level === 1 ? 'point' : 'points'}, both would get about the same.`;
}

/** Shows a number with some decimals at most. */
const shown = (number: number, digits: number): string =>
  number.toLocaleString('en-US', { maximumFractionDigits: digits });

/** Says which score of the original is as good as one of a conversion that multiplies all points. */
export function alike(factor: number, best: number, [old, fresh]: readonly string[]): string {
  const [here, there] = [best, best / factor].map((points) => shown(points, points < 10 ? 2 : 0));
  return `All points are multiplied by ${shown(factor, 3)} in ${fresh}, so ${here} there is as good as ${there} in ${old}.`;
}
