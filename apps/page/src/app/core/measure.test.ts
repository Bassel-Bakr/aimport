// Tests for the numbers next to the pictures.

import { expect, test } from 'bun:test';

import type { Scene } from './data';
import { above, bounds, measure, overview } from './measure';
import { eyesAt } from './tracks';
import type { Vec3 } from './vectors';

/** Returns a scene with a bot that goes 10 cm to the right in each picture, 3 m ahead of the player. */
function scene(isHelper: boolean, player: number[] = []): Scene {
  const track = [0, 1, 2, 3].flatMap((step) => [0, 300, 10 * step, 50, 1, 1]);
  const bot = { shape: 'sphere', radius: 10, height: 20, is_helper: isHelper };
  const parts = { rate: 60, eyes: [0, 0, 0], player, tracks: [track], bots: [bot], blocks: [] };
  return parts as unknown as Scene;
}

test('the speed and the place of a bot are measured', () => {
  const { speed, far, high, wide } = measure(scene(false));
  expect(speed).toBeCloseTo(6);
  expect(far?.map((end) => end.toFixed(1))).toEqual(['3.0', '3.0']);
  expect(high).toEqual([0.5, 0.5]);
  expect(wide).toEqual([0.2, 0.2]);
});

test('helpers do not count', () => {
  expect(measure(scene(true))).toEqual({ speed: null, far: null, high: null, wide: null });
  expect(bounds(scene(true))).toEqual({ low: [0, 0, 0], high: [0, 0, 0] });
});

test('the box is around the player and the bots', () => {
  expect(bounds(scene(false))).toEqual({ low: [0, 0, 0], high: [300, 30, 50] });
});

test('a player who moves changes the distances and the box', () => {
  const moving = scene(false, [0, 0, 0, -100, 0, 0, -200, 0, 0, -300, 0, 0]);
  expect(measure(moving).far?.map((end) => end.toFixed(1))).toEqual(['3.0', '5.0']);
  expect(bounds(moving)).toEqual({ low: [-300, 0, 0], high: [300, 30, 50] });
  expect(eyesAt(moving, 1.5 / 60)).toEqual([-150, 0, 0]);
  expect(eyesAt(moving, 9)).toEqual([-300, 0, 0]);
  expect(eyesAt(scene(false), 1)).toEqual([0, 0, 0]);
});

test('a camera above a smaller copy with a player high up shows the same part of it', () => {
  const large = overview(scene(false));
  const own = { offset: [10, 20, 900] as Vec3, span: large.span / 2, lowest: -800, highest: 0 };
  expect(large).toMatchObject({ offset: [150, 15, 560], span: 600, lowest: 0 });
  expect(above(large.offset, large, own)).toEqual([10, 20, -520]);
  const [x, y, z] = large.offset;
  expect(above([x + 100, y, z - 40], large, own)).toEqual([60, 20, -540]);
});

/** Returns something that is at a place. */
const at = (place: Vec3) => ({ state: { place } });

test('blocks that stand for bots are in the box, but not how deep they are', () => {
  const changes = [at([500, -40, -5000]), at([200, 60, 0])];
  const block = { ...at([-700, 0, 0]), changes };
  const own = scene(false);
  own.blocks = [
    { ...block, ball: 26 },
    { ...at([9000, 0, 0]), changes: [], ball: null },
  ] as unknown as Scene['blocks'];
  expect(bounds(own)).toEqual({ low: [-700, -40, 0], high: [500, 60, 50] });
});
