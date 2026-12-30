// Reads the places and the sizes of bots.

import type { BlockState, Cast, Scene, Size, Turned } from './data';
import { type Vec3, length, minus, plus } from './vectors';

/** How many numbers a track has for each moment. */
export const PARTS = 6;

/** How many numbers there are for each moment of how a bot is turned. */
const TURNS = 5;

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

/** Returns how a bot is turned at a moment, if somebody can see that. */
export function turnAt(turns: number[], index: number): Turned | undefined {
  if (!turns.length) return undefined;
  const [x, y, z, w, aside] = turns.slice(TURNS * index, TURNS * (index + 1));
  return [x, y, z, w, aside];
}

/** Returns a turn that is a part of the shorter way from one to another. The opposite numbers of a quaternion are the same turn. */
export function turning(from?: Turned, to = from, part = 0): Turned | undefined {
  if (!from || !to) return from;
  const [x, y, z, w, aside] = from;
  const alike = x * to[0] + y * to[1] + z * to[2] + w * to[3];
  const side = alike < 0 ? -1 : 1;
  const mix = (own: number, other: number) => own + (other - own) * part;
  return [
    mix(x, side * to[0]),
    mix(y, side * to[1]),
    mix(z, side * to[2]),
    mix(w, side * to[3]),
    mix(aside, to[4]),
  ];
}

/** Returns the eyes of the player at a moment. */
export function eyesOf({ eyes, player }: Scene, index: number): Vec3 {
  if (!player.length) return eyes;
  const [x, y, z] = player.slice(3 * index, 3 * (index + 1));
  return [x, y, z];
}

/** Returns the moment of a scene at a time. Nothing moves any more once its run is over. */
export function momentAt({ rate, time_limit }: Scene, time: number): number {
  return Math.min(time, time_limit ?? Infinity) * rate;
}

/** Returns the eyes of the player at a time. */
export function eyesAt(scene: Scene, time: number): Vec3 {
  const last = scene.player.length / 3 - 1;
  if (last < 0) return scene.eyes;
  const exact = Math.min(momentAt(scene, time), last);
  const index = Math.floor(exact);
  const from = eyesOf(scene, index);
  const way = minus(eyesOf(scene, Math.min(index + 1, last)), from);
  return plus(from, way, length(way) > JUMP ? 0 : exact - index);
}

/** Returns how the blocks are at a time that change during a run. */
export function blocksAt(scene: Scene, time: number): BlockState[] {
  const now = momentAt(scene, time);
  return scene.blocks.map(
    ({ state, changes }) => changes.findLast(({ moment }) => moment <= now)?.state ?? state,
  );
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
