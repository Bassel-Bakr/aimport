// Tests for the tables of features.

import { expect, test } from 'bun:test';

import { type Feature, type Section, count, find } from './features';
import { SECTIONS } from './pages.gen';

const SOME: Section[] = [
  {
    title: 'Bots',
    note: '',
    features: [
      { names: ['<code>Jetpack</code>', 'Jetpack'], results: ['searched', 'close'], how: 'Slow' },
      { names: ['Jumps', '–'], results: ['left', null], how: 'No setting' },
    ],
  },
];

/** Returns the first names of all features that somebody finds. */
const names = (wanted: Parameters<typeof find>[1]): string[] =>
  find(SOME, wanted).flatMap(({ features }) => features.map((feature) => feature.names[0]));

/** Tells whether a feature has both names and at least one result. */
const isWhole = ({ results, names: both }: Feature): boolean =>
  results.some(Boolean) && both.every(Boolean);

test('only what the game of the original has is there', () => {
  expect(names({ from: 0, only: null, words: '' })).toHaveLength(2);
  expect(names({ from: 1, only: null, words: '' })).toEqual(['<code>Jetpack</code>']);
});

test('a result and words choose features, but not the marks of HTML', () => {
  expect(names({ from: 0, only: 'left', words: '' })).toEqual(['Jumps']);
  expect(names({ from: 0, only: null, words: 'slow JET' })).toEqual(['<code>Jetpack</code>']);
  expect(names({ from: 0, only: null, words: 'code' })).toEqual([]);
});

test('results are counted for one game', () => {
  expect(count(SOME, 0)).toEqual({ same: 0, close: 0, searched: 1, left: 1 });
  expect(count(SOME, 1)).toEqual({ same: 0, close: 1, searched: 0, left: 0 });
});

test('the docs have tables with every result', () => {
  const counts = count(SECTIONS, 0);
  expect(Object.values(counts).every((number) => number > 0)).toBe(true);
  expect(SECTIONS.flatMap(({ features }) => features).every(isWhole)).toBe(true);
});
