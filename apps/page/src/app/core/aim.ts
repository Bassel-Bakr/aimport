// Finds what a shot of the player meets.

import type { Cast, Living } from './data';
import { sized } from './tracks';
import { type Vec3, dot, minus } from './vectors';

/** Limits in one direction: where a ray begins, its speed, and half the width around 0. */
type Slab = [number, number, number];

/** What a shot meets. */
export interface Target<T> {
  /** How far away it is. */
  far: number;
  /** The bot. */
  bot: T;
  /** Whether it is the head. */
  isHead: boolean;
}

/** Returns how far a ray reaches until it meets a ball around a point, or infinity. */
function meetsBall(from: Vec3, way: Vec3, middle: Vec3, radius: number): number {
  const to = minus(middle, from);
  const along = dot(to, way);
  const left = radius * radius - dot(to, to) + along * along;
  const far = along - Math.sqrt(Math.max(left, 0));
  return left < 0 || far < 0 ? Infinity : far;
}

/** Returns how far a ray reaches until it is within all limits, or infinity. */
function meetsSlabs(slabs: Slab[], first = 0, last = Infinity): number {
  let [start, end] = [first, last];
  for (const [place, speed, half] of slabs) {
    if (Math.abs(speed) < 1e-9) {
      if (Math.abs(place) > half) return Infinity;
      continue;
    }
    const [one, other] = [(-half - place) / speed, (half - place) / speed];
    start = Math.max(start, Math.min(one, other));
    end = Math.min(end, Math.max(one, other));
  }
  return start <= end ? start : Infinity;
}

/** Returns how far a ray reaches until it meets the body of a bot, or infinity. */
function meetsBody(from: Vec3, way: Vec3, middle: Vec3, { shape, radius, height }: Cast): number {
  if (shape === 'sphere') return meetsBall(from, way, middle, radius);
  const place = minus(from, middle);
  const upright: Slab = [place[2], way[2], height / 2];
  if (shape === 'box') {
    return meetsSlabs([[place[0], way[0], radius], [place[1], way[1], radius], upright]);
  }
  const a = way[0] ** 2 + way[1] ** 2;
  const b = place[0] * way[0] + place[1] * way[1];
  const c = place[0] ** 2 + place[1] ** 2 - radius * radius;
  if (a < 1e-12) return c > 0 ? Infinity : meetsSlabs([upright]);
  const root = b * b - a * c;
  if (root < 0) return Infinity;
  const [start, end] = [(-b - Math.sqrt(root)) / a, (-b + Math.sqrt(root)) / a];
  return end < 0 ? Infinity : meetsSlabs([upright], Math.max(0, start), end);
}

/** Returns a kind of bot that is larger by the radius of a ball, so that a ray meets it where the ball would. */
function wider(kind: Cast, ball: number): Cast {
  const { radius, height, head } = kind;
  return {
    ...kind,
    radius: radius + ball,
    height: height + 2 * ball,
    head: head && [head[0] + ball, head[1]],
  };
}

/** Returns what a ray or a ball with a radius meets first: a bot and whether it is its head, or nothing. */
export function aimedAt<T extends Pick<Living, 'kind' | 'place' | 'size'>>(
  from: Vec3,
  way: Vec3,
  bots: T[],
  kinds: Cast[],
  ball = 0,
): Target<T> | null {
  let best: Target<T> | null = null;
  for (const bot of bots) {
    const kind = wider(sized(kinds[bot.kind], bot.size), ball);
    if (kind.is_helper) continue;
    const body = meetsBody(from, way, bot.place, kind);
    const [x, y, z] = bot.place;
    const head = kind.head
      ? meetsBall(from, way, [x, y, z + kind.head[1]], kind.head[0])
      : Infinity;
    const far = Math.min(body, head);
    if (far < (best?.far ?? Infinity)) best = { far, bot, isHead: head <= body };
  }
  return best;
}
