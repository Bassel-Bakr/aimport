// Reads the places and the sizes of bots.

import type { Cast, Size } from './data';
import type { Vec3 } from './vectors';

/** How many numbers a track has for each moment. */
export const PARTS = 6;

/** A bot at a moment of a track. */
export interface Placed {
  /** Its kind, or a negative number if there is no bot. */
  kind: number;
  /** Where it is. */
  place: Vec3;
  /** How wide and how high it is, as multiples of what its kind is. */
  size: Size;
}

/** Returns the bot at a moment of a track. */
export function momentOf(track: number[], index: number): Placed {
  const [kind, x, y, z, wide, tall] = track.slice(PARTS * index, PARTS * (index + 1));
  return { kind, place: [x, y, z], size: [wide, tall] };
}

/** Returns the size that is by a part of the way from one to another. */
export function between([wide, tall]: Size, to: Size, part: number): Size {
  return [wide + (to[0] - wide) * part, tall + (to[1] - tall) * part];
}

/** Returns a kind of bot with a size. Its head stays as far above the body, and grows with the width. */
export function sized(kind: Cast, [wide, tall]: Size): Cast {
  const { radius, height, head } = kind;
  const half = height / 2;
  return {
    ...kind,
    radius: radius * wide,
    height: height * tall,
    head: head && [head[0] * wide, half * tall + (head[1] - half) * wide],
  };
}
