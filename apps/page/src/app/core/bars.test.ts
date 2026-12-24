// Tests for the bars.

import { expect, test } from 'bun:test';

import { bars } from './bars';

test('both bars have one scale with room at its ends', () => {
  const [first, second] = bars(
    [
      [0, 10],
      [5, 20],
    ],
    false,
  );
  expect(first?.start).toBeCloseTo((100 * 3) / 26);
  expect(second?.start).toBeCloseTo((100 * 8) / 26);
  expect(second?.length).toBeCloseTo((100 * 15) / 26);
});

test('a speed begins at zero', () => {
  const [bar] = bars([[0, 10]], true);
  expect(bar?.start).toBe(0);
  expect(bar?.length).toBeGreaterThan(80);
});

test('bots that stay at one distance have a bar without a length', () => {
  expect(bars([[3, 3], null], false)).toEqual([{ start: 50, length: 0 }, null]);
});
