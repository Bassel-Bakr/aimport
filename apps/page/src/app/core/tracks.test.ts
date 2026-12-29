// Tests how bots turn between two moments.

import { expect, test } from 'bun:test';

import type { Turned } from './data';
import { turnAt, turning } from './tracks';
import { type Vec3, axesBy, axesOf } from './vectors';

/** Returns a turn to the right by so many degrees, with the usual sign of its numbers or the opposite one. */
const aside = (degrees: number, sign = 1): Turned => {
  const half = (degrees * Math.PI) / 360;
  return [0, 0, sign * Math.sin(half), sign * Math.cos(half), 1];
};

/** Expects that something is turned like something else. */
function expectSame(one: Vec3[], other: Vec3[]): void {
  const wanted = other.flat();
  one.flat().forEach((part, i) => expect(part).toBeCloseTo(wanted[i], 6));
}

test('axes follow a quaternion', () => {
  expectSame(axesBy(aside(90)), [
    [0, 1, 0],
    [-1, 0, 0],
    [0, 0, 1],
  ]);
  const half = Math.PI / 12;
  expectSame(axesBy([0, -Math.sin(half), 0, Math.cos(half)]), axesOf([0, 30, 0]));
});

test('bots turn by the shorter way', () => {
  const middle = axesOf([0, 0, 180]);
  for (const sign of [1, -1]) {
    expectSame(axesBy(turning(aside(170), aside(-170, sign), 0.5) ?? []), middle);
  }
});

test('bots without turns have none', () => {
  expect(turnAt([], 3)).toBeUndefined();
  expect(turning(undefined, aside(20), 0.5)).toBeUndefined();
  expect(turnAt([...aside(0), ...aside(90)], 1)).toEqual(aside(90));
});
