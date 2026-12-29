// Tests of the settings of the points.

import { expect, test } from 'bun:test';

import type { Duel, Field, Sheet } from './data';
import { alike, gains, knobs, presets, scale, turn, verdict } from './scoring';

/** Returns a copy with a kill, a hit, a miss and the accuracy, with these values. */
function sheet(values: string[]): Sheet {
  const keys = ['Kill', 'Hit', 'Miss', 'Accuracy'];
  const whats = ['kill', 'hit', 'miss', 'accuracy'] as const;
  const fields = values.map((value, i) => ({ key: keys[i], value }) as Field);
  const top = { id: 'top', kind: 'scenario', name: '', is_used: true, fields, lists: [] } as const;
  const dials = whats.map((what, i) => ({
    what,
    group: 'top',
    key: keys[i],
    states: what === 'accuracy' ? (['NONE', 'ACCURACY'] as [string, string]) : null,
  }));
  const groups = [{ ...top, lists: [] }];
  const about = { group: 'top', text: null, picks: [], tags: null, can_add: false };
  return {
    groups,
    items: [],
    kinds: [],
    colours: null,
    light: null,
    has_paths: false,
    is_old: false,
    dials,
    about,
  };
}

/** Returns a player with these points. */
const rival = (points: number) => ({ rate: 1, accuracy: 75, points });

/** Returns two players with these points. */
function duel(fast: number, careful: number, level: number | null): Duel {
  return { fast: rival(fast), careful: rival(careful), level, balanced: level };
}

test('settings have their values', () => {
  const all = knobs(sheet(['1.0', '0.0', '0.5', 'Accuracy']));
  expect(all.map(({ value }) => value)).toEqual([1, 0, 0.5, 1]);
  expect(gains(all).map(({ what }) => what)).toEqual(['kill']);
  expect(turn(all[3], 0)).toEqual({ do: 'set', group: 'top', key: 'Accuracy', value: 'NONE' });
  expect(turn(all[2], 1.25)).toEqual({ do: 'set', group: 'top', key: 'Miss', value: '1.25' });
});

test('settings that are missing or have another use are left out', () => {
  expect(knobs(sheet(['1'])).map(({ what }) => what)).toEqual(['kill']);
  expect(knobs(sheet(['1', '0', '0', 'CRITICAL RATE'])).length).toBe(3);
});

test('without any points, a kill and a hit can both be changed', () => {
  expect(gains(knobs(sheet(['0', '0', '0', 'NONE']))).length).toBe(2);
});

test('accuracy costs twice as much as balance', () => {
  expect(presets(1.2).map(({ miss }) => miss)).toEqual([0, 1.2, 2.4]);
  expect(presets(null).length).toBe(1);
});

test('the slider reaches the value', () => {
  const all = knobs(sheet(['1', '0', '0', 'NONE']));
  expect(scale(all, 0)).toEqual({ max: 3, step: 0.05 });
  expect(scale(all, 40).max).toBe(40);
});

test('a score of a conversion with other points is compared with the original', () => {
  const games = ['KovaaKs', 'Aimbeast'];
  expect(alike(10, 12000, games)).toBe(
    'All points are multiplied by 10 in Aimbeast, so 12,000 there is as good as 1,200 in KovaaKs.',
  );
  expect(alike(0.25, 100, games)).toContain('by 0.25 in Aimbeast, so 100 there is as good as 400 ');
});

test('the better player wins', () => {
  expect(verdict(duel(125, 89, 1.2), 0.5)).toBe(
    'Speed wins by 36 points. If a miss cost 1.2 points, both would get about the same.',
  );
  expect(verdict(duel(100, 101, null), 0)).toBe('Accuracy wins by 1 point, whatever a miss costs.');
  expect(verdict(duel(100, 101, 1.2), 1.2)).toBe('Both get about the same.');
});
