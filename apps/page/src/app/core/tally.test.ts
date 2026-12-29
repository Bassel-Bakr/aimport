// Tests for what the screen of KovaaKs shows about a run.

import { expect, test } from 'bun:test';

import type { Count } from './run';
import { RESULTS, clockOf, panelOf } from './tally';

/** Returns a run with this many shots and hits, this score and this time. */
function count(shots: number, hits: number, score: number, time: number): Count {
  const sums = { shots, hits, damage: 120.5, possible: 241 };
  return { kills: 0, shots, hits, damage: 0, deaths: 0, health: 1, time, score, sums };
}

test('the clock shows hundredths in the last ten seconds', () => {
  expect([65.9, 60, 10, 9.876, 0].map(clockOf)).toEqual(['1:05', '1:00', '10.00', '9.87', '--:--']);
});

test('what has not happened yet has no number', () => {
  expect(panelOf(count(0, 0, 0, 0))).toBe('Accuracy: --/-- (%)   SPM: 0');
  expect(panelOf(count(5, 0, 0, 1))).toBe('Accuracy: --/5 (%)   SPM: 0');
  expect(panelOf(count(56, 34, 1234.5, 30))).toBe('Accuracy: 34/56 (60.7%)   SPM: 2,469');
});

test('a result has the digits of the game', () => {
  const played = count(56, 34, 1234.5, 30);
  const [accuracy, damage, score] = ['Accuracy', 'Damage', 'Score'].map((name) =>
    RESULTS[name]?.(played),
  );
  expect(accuracy).toBe('34 / 56, 60.71%');
  expect(damage).toBe('120.5 / 241, 50%');
  expect(score).toBe('1,234.50');
});
