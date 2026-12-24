// Tests for the projectiles of the player.

import { expect, test } from 'bun:test';

import type { Projectile } from './data';
import { type Flying, fly, launch } from './flight';

const BALL: Projectile = { speed: 1000, gravity: 980, radius: 5, blast: 0 };

/** Lets a projectile fly ahead for a second in many frames, with a target at a distance along the x axis. */
function shoot(kind: Projectile, target: number): { end: Flying | null; met: number | null } {
  let all = [launch(kind, [0, 0, 0], [1, 0, 0])];
  let met: number | null = null;
  for (let frame = 0; frame < 100; frame++) {
    const { left, ended } = fly(kind, all, 0.01, (from, _, far) => {
      const way = target - from[0];
      return way <= far ? { far: way } : null;
    });
    all = left;
    met = ended[0]?.place[0] ?? met;
  }
  return { end: all[0] ?? null, met };
}

test('a projectile flies with its speed and falls', () => {
  const { end } = shoot(BALL, Infinity);
  expect(end?.place[0]).toBeCloseTo(1000);
  expect(end?.place[2]).toBeCloseTo(-490);
});

test('a projectile ends where it meets something', () => {
  const { end, met } = shoot({ ...BALL, gravity: 0 }, 505);
  expect(end).toBeNull();
  expect(met).toBeCloseTo(505);
});
