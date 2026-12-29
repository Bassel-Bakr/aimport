// Tests for stretches of the time.

import { expect, test } from 'bun:test';

import type { Scene } from './data';
import { around, looped, moved, present } from './stretch';

/** Returns a track with a moment for each kind, 10 cm after each other. */
const track = (kinds: number[]): number[] =>
  kinds.flatMap((kind, step) => [kind, 10 * step, 0, 0, 1, 1]);

/** Returns a scene with a moment for each second and some tracks. */
const scene = (tracks: number[][]): Scene =>
  ({ rate: 1, tracks, bots: [{ name: 'a' }, { name: 'b' }] }) as unknown as Scene;

test('a stretch is around the time, and stays in the pictures', () => {
  expect(around(20)).toEqual([17.5, 22.5]);
  expect(around(0)).toEqual([0, 5]);
  expect(around(60)).toEqual([55, 60]);
});

test('its ends never pass each other', () => {
  expect(moved([10, 20], 0, 12.34)).toEqual([12.3, 20]);
  expect(moved([10, 20], 0, 30)).toEqual([19.5, 20]);
  expect(moved([10, 20], 1, 5)).toEqual([10, 10.5]);
  expect(moved([10, 20], 1, 99)).toEqual([10, 60]);
});

test('the time goes on at the start after the end', () => {
  expect(looped(60.1, null)).toBe(0);
  expect(looped(12, [10, 20])).toBe(12);
  expect(looped(20, [10, 20])).toBe(10);
  expect(looped(3, [10, 20])).toBe(10);
});

test('only bots that are there for a while can be chosen', () => {
  const tracks = [track([0, 0, 0, 0]), track([-1, 0, 0, 0]), track([1, 1, 0, 0])];
  expect(present(scene(tracks), [0, 4])).toEqual([
    { slot: 0, name: 'a, place 1' },
    { slot: 1, name: 'a, place 2' },
    { slot: 2, name: 'b' },
  ]);
  expect(present(scene([track([-1, -1, -1, 0])]), [0, 4])).toEqual([]);
  expect(present(scene(tracks), [2, 4]).map(({ name }) => name)).toEqual([
    'a, place 1',
    'a, place 2',
    'a, place 3',
  ]);
});

test('a bot that jumps to another place is not the same one', () => {
  const far = track([0, 0, 0]);
  far[13] = 5000;
  expect(present(scene([far]), [1, 3])).toEqual([]);
  expect(present(scene([far]), [0, 3])).toHaveLength(1);
});
