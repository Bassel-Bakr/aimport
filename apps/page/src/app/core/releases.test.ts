// Tests for the list of versions.

import { expect, test } from 'bun:test';

import { RELEASES } from './pages.gen';

test('every version has a day and changes', () => {
  expect(RELEASES.length).toBeGreaterThan(1);
  for (const { version, date, changes } of RELEASES) {
    expect(version).toMatch(/^\d+\.\d+\.\d+/);
    expect(date).toMatch(/^\d+ \w+ \d{4}$/);
    expect(changes.every(({ texts }) => texts.length && texts.every(Boolean))).toBe(true);
    expect(changes).not.toBeEmpty();
  }
});

test('the newest version is the first one', () => {
  const days = RELEASES.map(({ date }) => Date.parse(date));
  expect(days).toEqual(days.toSorted((a, b) => b - a));
});

test('a change that goes on in the next line is one text', () => {
  const all = RELEASES.flatMap(({ changes }) => changes.flatMap(({ texts }) => texts));
  expect(all.filter((text) => text.includes('\n') || text.startsWith('-'))).toEqual([]);
});
