// Tests for the shots of the player.

import { expect, test } from 'bun:test';

import { aimedAt } from './aim';
import type { Cast, Size } from './data';
import type { Vec3 } from './vectors';

const AHEAD: Vec3 = [1, 0, 0];
const EYES: Vec3 = [0, 0, 0];

/** Returns a kind of bot with a radius of 20 cm and a height of 200 cm. */
const cast = (more: Partial<Cast>): Cast =>
  ({ shape: 'cylinder', radius: 20, height: 200, is_helper: false, ...more }) as Cast;

/** Returns a bot of the first kind at a place. */
const at = (...place: Vec3) => ({ kind: 0, place, size: [1, 1] as Size });

test('the first bot in the way is met', () => {
  const [near, far] = [at(300, 0, 0), at(500, 0, 0)];
  for (const shape of ['sphere', 'cylinder', 'box'] as const) {
    const target = aimedAt(EYES, AHEAD, [far, near], [cast({ shape })]);
    expect(target?.bot).toBe(near);
    expect(target?.far).toBeCloseTo(280);
  }
});

test('a shot beside a bot or away from it meets nothing', () => {
  expect(aimedAt(EYES, AHEAD, [at(300, 21, 0)], [cast({})])).toBeNull();
  expect(aimedAt(EYES, AHEAD, [at(300, 0, 101)], [cast({})])).toBeNull();
  expect(aimedAt(EYES, AHEAD, [at(-300, 0, 0)], [cast({})])).toBeNull();
});

test('the head counts as the head', () => {
  const kind = cast({ head: [15, 110] });
  expect(aimedAt(EYES, AHEAD, [at(300, 0, -110)], [kind])?.isHead).toBe(true);
  expect(aimedAt(EYES, AHEAD, [at(300, 0, 0)], [kind])?.isHead).toBe(false);
});

test('a bot is met as large as it is now', () => {
  const kind = cast({ head: [15, 110] });
  const grown = { ...at(300, 0, 0), size: [3, 3] as Size };
  expect(aimedAt(EYES, AHEAD, [grown], [kind])?.far).toBeCloseTo(240);
  const above: Vec3 = [0, 0, 80];
  expect(aimedAt(above, AHEAD, [at(300, 0, 0)], [kind])?.isHead).toBe(false);
  const low = { ...at(300, 0, 0), size: [1, 0.5] as Size };
  expect(aimedAt(above, AHEAD, [low], [kind])).toBeNull();
  expect(aimedAt([0, 0, 60], AHEAD, [low], [kind])?.isHead).toBe(true);
});

test('a ball meets a bot that a ray misses', () => {
  const bots = [at(300, 25, 0)];
  expect(aimedAt(EYES, AHEAD, bots, [cast({ shape: 'sphere' })])).toBeNull();
  expect(aimedAt(EYES, AHEAD, bots, [cast({ shape: 'sphere' })], 10)?.bot).toBe(bots[0]);
});

test('helpers are not met', () => {
  expect(aimedAt(EYES, AHEAD, [at(300, 0, 0)], [cast({ is_helper: true })])).toBeNull();
});
