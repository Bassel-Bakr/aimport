// Tests for the numbers under the pictures.

import { expect, test } from 'bun:test';

import type { Scene } from './data';
import { bounds, measure } from './measure';

/** Returns a scene with a bot that goes 10 cm to the right in each picture, 3 m ahead of the player. */
function scene(isHelper: boolean): Scene {
  const track = [0, 1, 2, 3].flatMap((step) => [0, 300, 10 * step, 50, 1, 1]);
  const bot = { shape: 'sphere', radius: 10, height: 20, is_helper: isHelper };
  return { rate: 60, eyes: [0, 0, 0], tracks: [track], bots: [bot] } as unknown as Scene;
}

test('the speed and the place of a bot are measured', () => {
  const { speed, far, high } = measure(scene(false));
  expect(speed).toBe('6.0 m/s');
  expect(far).toBe('3.0 to 3.0 m');
  expect(high).toBe('0.5 to 0.5 m');
});

test('helpers do not count', () => {
  expect(measure(scene(true)).speed).toBe('no bots');
  expect(bounds(scene(true))).toEqual({ low: [0, 0, 0], high: [0, 0, 0] });
});

test('the box is around the player and the bots', () => {
  expect(bounds(scene(false))).toEqual({ low: [0, 0, 0], high: [300, 30, 50] });
});
