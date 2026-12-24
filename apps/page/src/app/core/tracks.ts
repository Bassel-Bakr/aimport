// Reads the places and the sizes of bots.

import type { Cast, Scene, Size } from './data';
import { type Vec3, length, minus, plus } from './vectors';

/** How many numbers a track has for each moment. */
export const PARTS = 6;

/** A way in centimetres from one moment to the next that is a jump to another place. */
export const JUMP = 400;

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

/** Returns the eyes of the player at a moment. */
export function eyesOf({ eyes, player }: Scene, index: number): Vec3 {
  if (!player.length) return eyes;
  const [x, y, z] = player.slice(3 * index, 3 * (index + 1));
  return [x, y, z];
}

/** Returns the eyes of the player at a time. */
export function eyesAt(scene: Scene, time: number): Vec3 {
  const last = scene.player.length / 3 - 1;
  if (last < 0) return scene.eyes;
  const exact = Math.min(time * scene.rate, last);
  const index = Math.floor(exact);
  const from = eyesOf(scene, index);
  const way = minus(eyesOf(scene, Math.min(index + 1, last)), from);
  return plus(from, way, length(way) > JUMP ? 0 : exact - index);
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
