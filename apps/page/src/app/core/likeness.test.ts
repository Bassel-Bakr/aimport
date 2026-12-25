// Tests of the comparison of scenarios.

import { expect, test } from 'bun:test';

import type { Traits } from './data';
import { ASPECTS, USUAL, liken } from './likeness';

/** Six still targets that die at once. */
const CLICKING: Traits = {
  size: 1,
  count: 6,
  area: 10,
  speed: 0,
  turns: 0,
  distance: 100,
  kill_time: 0,
  kept: 0.8,
};

/** Compares the six targets with others in the usual way. */
const like = (other: Partial<Traits>) => liken(CLICKING, { ...CLICKING, ...other }, USUAL);

test('the same targets look the same', () => {
  expect(like({})).toEqual({ closeness: 1, text: 'Looks the same' });
});

test('the largest differences are named first', () => {
  const { closeness, text } = like({ size: 0.94, distance: 200 });
  expect(closeness).toBeCloseTo(0.94 * 0.5 ** 0.25);
  expect(text).toBe('200 m away instead of 100 m, targets 6% smaller');
});

test('targets are only named once', () => {
  expect(like({ size: 0.8, area: 5 }).text).toBe('Targets closer together, 20% smaller');
});

test('numbers and speeds have words', () => {
  expect(like({ count: 1 }).text).toBe('1 target');
  expect(like({ size: 2.5 }).text).toBe('Targets 2.5 times as large');
  expect(like({ speed: 40 }).text).toBe('Targets move');
  const moving = { ...CLICKING, speed: 40 };
  expect(liken(moving, { ...moving, speed: 50 }, USUAL).text).toBe('25% faster');
  expect(liken(moving, { ...moving, turns: 3 }, USUAL).text).toBe('Turns more often');
});

test('clicking and tracking are never alike', () => {
  const { closeness, text } = like({ kill_time: null });
  expect(closeness).toBeLessThan(0.05);
  expect(text).toBe('Targets last longer');
});

test('the scoring only counts if somebody wants that', () => {
  expect(like({ kept: 0.3 }).closeness).toBe(1);
  const all = new Set(ASPECTS.map(({ aspect }) => aspect));
  const { closeness, text } = liken(CLICKING, { ...CLICKING, kept: 0.3 }, all);
  expect(closeness).toBeCloseTo(0.5);
  expect(text).toBe('Misses cost more');
});
