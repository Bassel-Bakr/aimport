// Tests of shapes with points.

import { expect, test } from 'bun:test';

import {
  FIGURES,
  type Figure,
  changeOf,
  filled,
  isInside,
  onEdge,
  outlineOf,
  ownOf,
  placedAt,
  shareOf,
  spotsOf,
} from './figure';
import type { Spot } from './shape';

const CIRCLE: Figure = {
  use: 'spawns',
  kind: 'circle',
  corners: 6,
  own: [
    [-0.5, 0],
    [0, 0.5],
    [0.5, 0],
  ],
  spread: 'edge',
  count: 12,
  middle: [1000, 0, 300],
  width: 400,
  height: 400,
  turn: [0, 0, 0],
  isOnly: true,
  bot: 'One',
  speed: 800,
};

/** Returns the distances from each point to the next one, and back to the first one. */
const gaps = (spots: Spot[]): number[] =>
  spots.map(([x, y], i) => {
    const [u, v] = spots[(i + 1) % spots.length];
    return Math.hypot(u - x, v - y);
  });

test('all shapes fill their box and have the wanted count on their edge', () => {
  for (const { kind } of FIGURES.filter((it) => it.kind !== 'own')) {
    const figure = { ...CIRCLE, kind, width: 600, height: 200, count: 17 };
    const { line } = outlineOf(figure);
    const xs = line.map(([x]) => x);
    expect([Math.min(...xs), Math.max(...xs)].map(Math.round)).toEqual([-300, 300]);
    expect(spotsOf(figure)).toHaveLength(17);
  }
});

test('points on an edge have the same distance', () => {
  const round = gaps(spotsOf(CIRCLE));
  expect(Math.max(...round) - Math.min(...round)).toBeLessThan(0.5);
  const ends = spotsOf({ ...CIRCLE, kind: 'line', count: 3 });
  expect(ends).toEqual([
    [-200, 0],
    [0, 0],
    [200, 0],
  ]);
  expect(spotsOf({ ...CIRCLE, kind: 'line', count: 1 })).toEqual([[0, 0]]);
});

test('a square has a point at each corner', () => {
  const figure: Figure = { ...CIRCLE, kind: 'box', spread: 'corners' };
  expect(spotsOf(figure)).toHaveLength(4);
  expect(spotsOf({ ...figure, kind: 'star', corners: 5 })).toHaveLength(10);
});

test('a filled shape has about the wanted count, all inside', () => {
  for (const kind of ['circle', 'polygon', 'box', 'star'] as const) {
    for (const count of [1, 7, 20, 100, 500]) {
      const { line } = outlineOf({ ...CIRCLE, kind });
      const spots = filled(line, count);
      expect(Math.abs(spots.length - count)).toBeLessThanOrEqual(Math.max(1, count * 0.1));
      expect(spots.every((spot) => isInside(line, spot))).toBe(true);
    }
  }
});

test('a filled shape is even', () => {
  const spots = spotsOf({ ...CIRCLE, spread: 'filled', count: 50 });
  const nearest = spots.map(([x, y], i) =>
    Math.min(...spots.map(([u, v], j) => (i === j ? Infinity : Math.hypot(u - x, v - y)))),
  );
  expect(Math.max(...nearest) - Math.min(...nearest)).toBeLessThan(0.01);
});

test('waypoints need three points, and go back along an open line', () => {
  const path: Figure = { ...CIRCLE, use: 'path', count: 1 };
  expect(spotsOf(path)).toHaveLength(3);
  expect(spotsOf({ ...path, kind: 'line' }).length).toBeGreaterThanOrEqual(3);
  expect(spotsOf({ ...path, kind: 'wave', count: 10 })).toHaveLength(18);
  expect(spotsOf({ ...path, spread: 'filled', count: 9 })).toHaveLength(9);
  expect(changeOf(path)).toMatchObject({ do: 'path', bot: 'One', speed: 800 });
});

/** Returns where a point of the circle is after a turn. */
const place = (turn: [number, number, number]) => placedAt({ ...CIRCLE, turn }, [[100, 50]])[0];

test('a shape turns around its middle', () => {
  expect(place([0, 0, 0])).toEqual([1000, 100, 350]);
  expect(place([0, 0, 90])).toEqual([900, 0, 350]);
  expect(place([90, 0, 0])).toEqual([1000, 50, 200]);
  expect(place([0, 90, 0])).toEqual([950, 100, 300]);
});

test('a regular shape is not stretched', () => {
  expect(shareOf({ ...CIRCLE, kind: 'box' })).toBe(1);
  expect(shareOf({ ...CIRCLE, kind: 'polygon', corners: 3 })).toBeCloseTo(Math.sqrt(0.75));
});

test("a shape of one's own begins with the corners of the last one", () => {
  expect(ownOf({ ...CIRCLE, kind: 'box' })).toHaveLength(4);
  expect(ownOf({ ...CIRCLE, kind: 'star', corners: 24 })).toHaveLength(40);
  expect(ownOf(CIRCLE)).toHaveLength(8);
  const own = outlineOf({ ...CIRCLE, kind: 'own' }).line;
  expect(own[0]).toEqual([-200, 0]);
});

test('a line without any length still has points', () => {
  expect(onEdge({ line: [[0, 0]], isClosed: true }, 2)).toHaveLength(2);
});
