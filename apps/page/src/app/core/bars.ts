// Draws ranges as bars on one scale.

import type { Range } from './measure';

const ROOM = 0.15;

/** A bar, in shares of its line. */
export interface Bar {
  /** Where it begins, in percent. */
  start: number;
  /** How long it is, in percent. */
  length: number;
}

/** Returns a bar for each range, with some room at both ends of the line. */
export function bars(ranges: (Range | null)[], fromZero: boolean): (Bar | null)[] {
  const ends = ranges.flatMap((range) => range ?? []);
  const room = (Math.max(...ends) - Math.min(...ends)) * ROOM || 1;
  const low = fromZero ? 0 : Math.min(...ends) - room;
  const whole = Math.max(...ends) + room - low;
  return ranges.map(
    (range) =>
      range && {
        start: (100 * (range[0] - low)) / whole,
        length: (100 * (range[1] - range[0])) / whole,
      },
  );
}
