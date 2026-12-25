// Tests for the numbers next to the pictures.

import { expect, test } from 'bun:test';

import type { Scene } from './data';
import { bounds, measure } from './measure';
import { eyesAt } from './tracks';

/** Returns a scene with a bot that goes 10 cm to the right in each picture, 3 m ahead of the player. */
function scene(isHelper: boolean, player: number[] = []): Scene {
  const track = [0, 1, 2, 3].flatMap((step) => [0, 300, 10 * step, 50, 1, 1]);
  const bot = { shape: 'sphere', radius: 10, height: 20, is_helper: isHelper };
  return { rate: 60, eyes: [0, 0, 0], player, tracks: [track], bots: [bot] } as unknown as Scene;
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
