// Tests of what changes in the list of scenarios.

import { expect, test } from 'bun:test';

import { difference } from './lists';

test('reading the list again says what is new and what is gone', () => {
  const old = new Set([1, 2, 3]);
  expect(difference(old, old)).toBe('Nothing has changed. There are 3 scenarios.');
  expect(difference(old, new Set([1, 2, 3, 4]))).toBe('1 new scenario.');
  expect(difference(old, new Set([1, 4, 5]))).toBe('2 new scenarios, 2 are gone.');
});
