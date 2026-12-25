// Measures how the bots of a scene move.

import type { Scene } from './data';
import { PARTS, eyesOf, momentOf } from './tracks';
import { type Vec3, length, minus } from './vectors';

const QUICKEST = 20000;

/** The ends of a range, in metres. */
export type Range = [number, number];

/** The numbers of a scene, with nothing if it has no bots. */
export interface Measures {
  /** Mean speed in metres per second. */
  speed: number | null;
  /** Distance from the player. */
  far: Range | null;
  /** Height above the eyes. */
  high: Range | null;
  /** How wide they are. */
  wide: Range | null;
}

/** A box along the axes. */
export interface Bounds {
  /** Its lowest corner. */
  low: Vec3;
  /** Its highest corner. */
  high: Vec3;
}

/** A target at a moment. */
interface Target {
  /** Its kind. */
  kind: number;
  /** Where it is, or nothing if there is none. */
  place: Vec3 | null;
  /** How wide it is, in centimetres. */
  wide: number;
}

/** Returns all places of the targets of a track, with nothing where there is none. */
function places({ bots }: Scene, track: number[]): Target[] {
  return Array.from({ length: track.length / PARTS }, (_, i) => {
    const { kind, place, size } = momentOf(track, i);
    const isTarget = kind >= 0 && !bots[kind].is_helper;
    const wide = isTarget ? 2 * bots[kind].radius * size[0] : 0;
    return { kind, place: isTarget ? place : null, wide };
  });
}

/** Returns the range of most numbers, given in centimetres. */
function range(list: number[]): Range | null {
  if (!list.length) return null;
  const sorted = list.toSorted((a, b) => a - b);
  const at = (share: number) => sorted[Math.floor((sorted.length - 1) * share)] / 100;
  return [at(0.05), at(0.95)];
}

/** Measures the targets of a scene. */
export function measure(scene: Scene): Measures {
  const far: number[] = [];
  const high: number[] = [];
  const widths: number[] = [];
  let way = 0;
  let steps = 0;
  for (const track of scene.tracks) {
    const all = places(scene, track);
    all.forEach(({ kind, place, wide }, i) => {
      if (!place) return;
      const from = minus(place, eyesOf(scene, i));
      far.push(length(from));
      high.push(from[2]);
      widths.push(wide);
      const next = all[i + 1];
      const step = next?.place && next.kind === kind ? length(minus(next.place, place)) : Infinity;
      if (step * scene.rate >= QUICKEST) return;
      way += step;
      steps++;
    });
  }
  const speed = steps ? (way * scene.rate) / steps / 100 : null;
  return { speed, far: range(far), high: range(high), wide: range(widths) };
}

/** Returns the box around the eyes of the player and all places of targets. */
export function bounds(scene: Scene): Bounds {
  const low: Vec3 = [...scene.eyes];
  const high: Vec3 = [...scene.eyes];
  const grow = (value: number, axis: number) => {
    low[axis] = Math.min(low[axis], value);
    high[axis] = Math.max(high[axis], value);
  };
  for (const { place } of scene.tracks.flatMap((track) => places(scene, track))) {
    place?.forEach(grow);
  }
  scene.player.forEach((value, i) => grow(value, i % 3));
  return { low, high };
}
