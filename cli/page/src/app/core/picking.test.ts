// Tests for pointing at items of the map.

import { expect, test } from 'bun:test';

import type { Item } from './data';
import { cornerOf, meet, pick } from './picking';
import type { Ray, Vec3 } from './vectors';

const DOWN: Ray = { from: [0, 0, 500], way: [0, 0, -1] };

/** Returns a cube of 1 m at a place. */
const cube = (middle: Vec3): Item =>
  ({
    middle,
    size: [100, 100, 100],
    axes: [
      [1, 0, 0],
      [0, 1, 0],
      [0, 0, 1],
    ],
  }) as Item;

test('the first item is picked', () => {
  const [low, high] = [cube([0, 0, 0]), cube([0, 0, 200])];
  expect(pick([low, high], DOWN, null)).toEqual({ item: high, far: 250 });
  expect(pick([cube([80, 0, 0])], DOWN, null).item).toBeNull();
});

test('nothing above the cut is picked', () => {
  const [low, high] = [cube([0, 0, 0]), cube([0, 0, 200])];
  expect(pick([low, high], DOWN, 100)).toEqual({ item: low, far: 450 });
});

test('a room around the camera is not in the way', () => {
  expect(meet(cube([0, 0, 500]), DOWN, 0)).toBeNull();
});

test('corners are at the ends of the axes', () => {
  expect(cornerOf(cube([0, 0, 200]), [1, -1, 1])).toEqual([50, -50, 250]);
  expect(cornerOf(cube([0, 0, 200]), [0, 0, -1])).toEqual([0, 0, 150]);
});
