// What the screen of KovaaKs shows about a run, while it goes on and at its end (docs/app.md, "Playing yourself").

import type { Count } from './run';

/** The seconds after which the screen shows new numbers. */
export const SAMPLE = 0.33;

/** From how many seconds on the clock shows minutes. */
const LATE = 10;

/** What stands for a number that is not there yet. */
const NONE = '--';

/** How a number becomes a text. */
interface Style {
  /** The fewest digits after its point. */
  least: number;
  /** The most of them. */
  most: number;
  /** Which way it is rounded. */
  round: 'halfEven' | 'halfExpand';
  /** Whether commas divide its thousands. */
  isGrouped: boolean;
}

/** Writes a number. */
function written(value: number, { least, most, round, isGrouped }: Style): string {
  return new Intl.NumberFormat('en-US', {
    minimumFractionDigits: least,
    maximumFractionDigits: most,
    roundingMode: round,
    useGrouping: isGrouped,
  }).format(value);
}

/** Returns a part of a whole in percent, or 0 without one. */
function percent(part: number, whole: number): number {
  return whole ? (100 * part) / whole : 0;
}

/** Writes a number below 100 with two digits. */
const digits = (value: number): string => String(Math.floor(value)).padStart(2, '0');

/** Writes the time that is left: minutes and seconds first, and seconds with hundredths at the end. */
export function clockOf(left: number): string {
  if (left <= 0) return '--:--';
  if (left > LATE) return `${Math.floor(left / 60)}:${digits(left % 60)}`;
  return `${Math.floor(left)}.${digits((100 * left) % 100)}`;
}

/** Writes the hits, the shots and the score in a minute of a run that goes on. What has not happened yet has no number. */
export function panelOf({ sums, score, time }: Count): string {
  const { shots, hits } = sums ?? { shots: 0, hits: 0 };
  const whole: Style = { least: 0, most: 0, round: 'halfEven', isGrouped: true };
  const count = (value: number) => (value ? written(value, whole) : NONE);
  const share = Math.min(percent(hits, shots), 100);
  const accuracy = hits
    ? written(share, { least: 1, most: 1, round: 'halfExpand', isGrouped: true })
    : '';
  const rate = score === null ? NONE : written(time ? (60 * score) / time : 0, whole);
  return `Accuracy: ${count(hits)}/${count(shots)} (${accuracy}%)   SPM: ${rate}`;
}

/** What the result of a run says, by the name of its row. */
export const RESULTS: Partial<Record<string, (count: Count) => string>> = {
  Accuracy: ({ sums }) => shareOf(sums ? [sums.hits, sums.shots] : [0, 0]),
  Damage: ({ sums }) => shareOf(sums ? [sums.damage, sums.possible] : [0, 0]),
  Score: ({ score }) =>
    score === null
      ? NONE
      : written(score, { least: 2, most: 2, round: 'halfEven', isGrouped: true }),
};

/** Returns how the result writes a number with some digits after its point at most. */
const style = (most: number): Style => ({ least: 0, most, round: 'halfEven', isGrouped: false });

/** Writes a part, its whole and how much of that it is. */
function shareOf([part, whole]: [number, number]): string {
  return `${written(part, style(1))} / ${written(whole, style(1))}, ${written(percent(part, whole), style(2))}%`;
}
