// Tests of the texts and the tags for a scenario.

import { expect, test } from 'bun:test';

import type { Scene, Traits } from './data';
import { aimOf, describe, split, suggest } from './describing';
import type { Knob } from './scoring';

/** Six still targets that die at once. */
const CLICKING: Traits = {
  size: 1,
  count: 6,
  area: 10,
  speed: 0,
  turns: 0,
  distance: 98,
  kill_time: 0,
  kept: 0.8,
};

/** One target that moves and lives for long. */
const TRACKING: Traits = { ...CLICKING, count: 1, speed: 30, turns: 0.5, kill_time: 4 };

/** Returns a scene with a ball that is 1.4 m wide and goes from one place to the next. */
function scene(places: number[][], more: Partial<Scene> = {}): Scene {
  const track = places.flatMap((place) => [0, ...place, 1, 1]);
  const bots = [{ shape: 'sphere', radius: 70, height: 140, is_helper: false }];
  const rest = { rate: 10, eyes: [0, 0, 0], player: [], time_limit: 60, kill_limit: null };
  return { ...rest, tracks: [track], bots, ...more } as unknown as Scene;
}

/** Returns a setting of the points. */
const knob = (what: Knob['what'], value: number): Knob => ({
  what,
  value,
  group: 'top',
  key: what,
  states: null,
});

test('still targets are described', () => {
  const knobs = [knob('kill', 1), knob('hit', 0), knob('miss', 0.5), knob('accuracy', 0)];
  expect(describe(scene([[9800, 0, 0]]), CLICKING, knobs)).toBe(
    'Static clicking. 6 targets 98 m away, each 1.4 m wide.\n60 seconds, 1 point for a kill, 0.5 points less for a miss.',
  );
});

test('a target that moves is described', () => {
  const moving = scene(
    [
      [1000, 0, 0],
      [1000, 80, 0],
    ],
    { time_limit: null, kill_limit: 20 },
  );
  expect(describe(moving, TRACKING, [knob('hit', 2), knob('accuracy', 1)])).toBe(
    'Tracking. One target 10 m away, 1.4 m wide. It moves at about 8 m/s and turns around about every 2 seconds. A target dies after 4 seconds of hits.\nNo time limit, ends after 20 kills, 2 points for a hit, the accuracy multiplies the score.',
  );
});

test('only the rules are known if nobody sees a target', () => {
  expect(describe(scene([]), null, [])).toBe('60 seconds.');
});

test('the highest score stands for points that are for neither kills nor hits', () => {
  const score = { best: { points: 2400, time: 60 } } as Scene['score'];
  const known = scene([], { score });
  expect(describe(known, null, [knob('kill', 0)])).toBe('60 seconds, at most 2400 points.');
  expect(describe(known, null, [knob('kill', 1)])).toBe('60 seconds, 1 point for a kill.');
});

test('the kind of aim follows from the hits and the movement', () => {
  expect(aimOf({ ...CLICKING, speed: 20 })).toBe('Dynamic clicking');
  expect(aimOf({ ...CLICKING, kill_time: 0.6 })).toBe('Target switching');
  expect(aimOf({ ...TRACKING, kill_time: 0.6 })).toBe('Tracking');
  expect(aimOf({ ...CLICKING, kill_time: null })).toBe('Tracking');
});

test('only words that the scenario lacks are suggested', () => {
  expect(split('VT, static,,')).toEqual(['VT', 'static']);
  const others = [
    { closeness: 0.9, tags: ['Somebody', 'STATIC', 'flick'] },
    { closeness: 0.8, tags: ['Precision'] },
    { closeness: 0.7, tags: ['Flick', 'precision'] },
    { closeness: 0.6, tags: [] },
  ];
  expect(suggest(['Static'], others)).toEqual(['Flick', 'Precision']);
  expect(suggest([], [])).toEqual([]);
  expect(suggest([], [{ closeness: 0.3, tags: ['Flick'] }])).toEqual([]);
  const many = Array.from({ length: 20 }, () => ({ closeness: 1, tags: ['Smooth'] }));
  expect(suggest([], [{ closeness: 1, tags: ['Clicking'] }, ...many])).toEqual(['Smooth']);
});
