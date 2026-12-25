// What a setting does to the way of a bot (docs/builder.md, "What a setting does").

import type { Field, Scene } from './data';
import { writtenLike } from './steps';
import { JUMP, PARTS, eyesOf, momentOf } from './tracks';
import { clamp, length, minus } from './vectors';

/** A bot at a moment, as the player sees it. */
export interface Seen {
  /** How far it is to the right, in radians. */
  x: number;
  /** How far up it is, in radians. */
  y: number;
  /** How wide half of it looks, in radians. */
  wide: number;
  /** How high half of it looks, in radians. */
  high: number;
  /** Whether it is not at the place where it was going before, so that nothing connects both. */
  isNew: boolean;
}

/** The ways of the same bot with two values, as the player sees them. */
export interface Ways {
  /** Both ways, with a gap wherever there is no bot. */
  lanes: [(Seen | null)[], (Seen | null)[]];
  /** Count of moments in a second. */
  rate: number;
  /** How far to the left, to the bottom, to the right and up all of it goes. */
  box: [number, number, number, number];
}

/** Seconds that an animation shows. */
export const SHOWN = 8;

const LEAST = 10;
const FROM_ZERO = 500;
const SMALL_FIRST = /shortest|smallest|min/i;

/** Returns other values of a setting that show what it does, the better one first. */
export function othersOf({ key, label, kind, unit, value, options }: Field): string[] {
  if (kind === 'switch') return [value === 'true' ? 'false' : 'true'];
  if (options.length) {
    const next = options[(options.indexOf(value) + 1) % options.length];
    return next === value ? [] : [next];
  }
  const old = Number(value);
  if (kind === 'text' || !value || Number.isNaN(old)) return [];
  if (!old) return [writtenLike(unit.startsWith('cm') ? FROM_ZERO : 1, value)];
  const half = kind === 'whole' ? Math.trunc(old / 2) : old / 2;
  const both = [old * 2, half].map((it) => writtenLike(Number(it.toPrecision(6)), value));
  return SMALL_FIRST.test(`${label ?? ''} ${key}`) ? both.toReversed() : both;
}

/** Returns how far a bot is from the same bot in another scene at most, in centimetres. One that is only in one of them counts as just enough to be shown. */
function apart(one: number[], other: number[]): number {
  const count = Math.min(one.length, other.length) / PARTS;
  let most = 0;
  for (let i = 0; i < count; i++) {
    const [a, b] = [momentOf(one, i), momentOf(other, i)];
    if (a.kind < 0 && b.kind < 0) continue;
    const isOne = a.kind < 0 || b.kind < 0;
    most = Math.max(most, isOne ? LEAST : length(minus(a.place, b.place)));
  }
  return most;
}

/** Returns an angle between half a turn to the left and half a turn to the right. */
const wrapped = (angle: number): number => Math.atan2(Math.sin(angle), Math.cos(angle));

/** Returns a way as the player sees it, from a direction to the right. */
function laneOf(scene: Scene, slot: number, front: number): (Seen | null)[] {
  const track = scene.tracks[slot];
  return Array.from({ length: Math.floor(track.length / PARTS) }, (_, i): Seen | null => {
    const { kind, place, size } = momentOf(track, i);
    if (kind < 0) return null;
    const before = i ? momentOf(track, i - 1) : null;
    const [x, y, z] = minus(place, eyesOf(scene, i));
    const far = Math.max(length([x, y, z]), 1);
    const { radius, height } = scene.bots[kind];
    return {
      x: wrapped(Math.atan2(y, x) - front),
      y: Math.asin(clamp(z / far, -1, 1)),
      wide: Math.atan((radius * size[0]) / far),
      high: Math.atan((height * size[1]) / 2 / far),
      isNew: before?.kind !== kind || length(minus(place, before.place)) > JUMP,
    };
  });
}

/** Returns the direction in which the player sees the middle of a way. */
function frontOf(scene: Scene, slot: number): number {
  const track = scene.tracks[slot];
  let [ahead, right] = [0, 0];
  for (let i = 0; i < track.length / PARTS; i++) {
    const { kind, place } = momentOf(track, i);
    if (kind < 0) continue;
    const [x, y] = minus(place, eyesOf(scene, i));
    const far = Math.max(Math.hypot(x, y), 1);
    [ahead, right] = [ahead + x / far, right + y / far];
  }
  return Math.atan2(right, ahead);
}

/** Compares a scene with the same one after a change. Returns the ways of the bot that has changed most, or nothing if all move the same. */
export function compared(old: Scene, next: Scene): Ways | null {
  const slots = Math.min(old.tracks.length, next.tracks.length);
  const changes = Array.from({ length: slots }, (_, i) => apart(old.tracks[i], next.tracks[i]));
  const slot = changes.indexOf(Math.max(...changes));
  if (slot < 0 || changes[slot] < LEAST) return null;
  const front = frontOf(old, slot);
  const lanes: Ways['lanes'] = [laneOf(old, slot, front), laneOf(next, slot, front)];
  const seen = lanes.flat().filter((it) => it !== null);
  const box: Ways['box'] = seen.reduce(
    ([left, low, right, top], { x, y, wide, high }) => [
      Math.min(left, x - wide),
      Math.min(low, y - high),
      Math.max(right, x + wide),
      Math.max(top, y + high),
    ],
    [Infinity, Infinity, -Infinity, -Infinity],
  );
  return { lanes, rate: old.rate, box };
}
