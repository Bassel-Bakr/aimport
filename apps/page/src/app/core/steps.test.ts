// Tests of the steps of numbers.

import { expect, test } from 'bun:test';

import { type Steps, type Turn, stepOf, turned, writtenLike } from './steps';

const UP: Turn = { by: 1, isFast: false, isFine: false };
const DOWN: Turn = { ...UP, by: -1 };

/** Turns the wheel some times. */
function often(value: number, turn: Turn, times: number, kind: Steps = {}): number {
  let now = value;
  for (let i = 0; i < times; i++) now = turned(now, value, turn, kind);
  return now;
}

test('a step follows from the number', () => {
  const steps = [2.2, 78, 6600, 0.33, 0.00001, -45].map((value) => stepOf(value, {}));
  expect(steps).toEqual([0.1, 1, 100, 0.01, 0.01, 1]);
  expect(stepOf(3, { isWhole: true })).toBe(1);
  expect(stepOf(2.2, { step: 10 })).toBe(10);
});

test('a step from 0 follows from the unit', () => {
  const steps = ['cm/s', 'cm', 's', 'HP'].map((unit) => stepOf(0, { unit }));
  expect(steps).toEqual([100, 10, 0.1, 1]);
});

test('steps do not add up mistakes', () => {
  expect(often(2.2, UP, 7)).toBe(2.9);
  expect(often(0.1, UP, 3)).toBe(0.13);
  expect(often(2.25, UP, 1)).toBe(2.35);
});

test('the step stays the same on the way down, which ends at 0', () => {
  expect(often(1, DOWN, 3)).toBe(0.7);
  expect(often(1, DOWN, 30)).toBe(0);
  expect(often(1, DOWN, 30, { isSigned: true })).toBe(-2);
  expect(often(-1, UP, 20)).toBe(1);
});

test('keys make steps larger and smaller', () => {
  expect(turned(2.2, 2.2, { ...UP, isFast: true }, {})).toBe(3.2);
  expect(turned(2.2, 2.2, { ...UP, isFine: true }, {})).toBe(2.21);
  expect(turned(3, 3, { ...UP, isFine: true }, { isWhole: true })).toBe(4);
  expect(turned(7, 7, { ...UP, isFine: true }, { step: 10, isSigned: true })).toBe(8);
});

test('limits hold', () => {
  expect(often(5, UP, 40, { min: 1, max: 6 })).toBe(6);
  expect(often(5, DOWN, 90, { min: 1, max: 6 })).toBe(1);
});

test('a number keeps its point', () => {
  expect(writtenLike(3, '2.9')).toBe('3.0');
  expect(writtenLike(3, '2')).toBe('3');
  expect(writtenLike(3.5, '2.9')).toBe('3.5');
});
