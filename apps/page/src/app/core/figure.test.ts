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
  ringOf,
  settled,
  shareOf,
  spotsOf,
  thingOf,
  tipped,
  wayAt,
} from './figure';
import type { Item } from './data';
import type { Spot } from './shape';
import { type Vec3, axesOf, length, minus } from './vectors';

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

/** Cubes in a circle on the ground. */
const CUBES: Figure = {
  ...CIRCLE,
  use: 'objects',
  count: 4,
  turn: [0, -90, 0],
  thing: thingOf({ id: 'cube', name: 'Cube' }),
};

/** Returns the places of the objects of a shape. */
function standing(figure: Figure): [Vec3, Vec3, Vec3][] {
  const change = changeOf(figure);
  return change.do === 'copies' ? change.places : [];
}

/** Tells whether two ways are the same, or opposite if that does not matter. */
const isAlong = (a: Vec3, b: Vec3): boolean =>
  Math.min(length(minus(a, b)), length(minus(a, minus([0, 0, 0], b)))) < 1e-3;

test('objects stand as they are if they do not follow the edge', () => {
  const thing = { ...thingOf({ id: 'ramp', name: 'Ramp' }), turn: [0, 0, 30] as Vec3 };
  const places = standing({ ...CUBES, thing });
  expect(places).toHaveLength(4);
  expect(places.map(([, , turn]) => turn)).toEqual(places.map(() => [0, 0, 30]));
  expect(places.every(([middle]) => middle[2] === 300)).toBe(true);
  expect(changeOf({ ...CUBES, thing })).toMatchObject({ do: 'copies', of: { kind: 'ramp' } });
});

test('objects that follow the edge of a lying shape stand upright', () => {
  const thing = { ...thingOf({ id: 'cube', name: 'Cube' }), isAlong: true };
  for (const [middle, , turn] of standing({ ...CUBES, thing, turn: [0, -90, 25], count: 7 })) {
    const [ahead, , up] = axesOf(turn);
    const out = minus(middle, CUBES.middle);
    expect(isAlong(up, [0, 0, 1])).toBe(true);
    expect(isAlong(ahead, [out[0] / length(out), out[1] / length(out), 0])).toBe(true);
  }
});

test('objects that follow the edge of a standing shape face the same way', () => {
  const thing = { ...thingOf({ id: 'cube', name: 'Cube' }), isAlong: true };
  const line = standing({ ...CUBES, thing, kind: 'line', turn: [0, 0, 40] });
  for (const [, , turn] of line) turn.forEach((it, i) => expect(it).toBeCloseTo([0, 0, 40][i]));
  for (const [, , turn] of standing({ ...CUBES, thing, turn: [0, 0, 40] })) {
    expect(isAlong(axesOf(turn)[0], axesOf([0, 0, 40])[0])).toBe(true);
  }
});

test('the way at a corner is halfway between both sides', () => {
  const outline = outlineOf({ ...CIRCLE, kind: 'box' });
  expect(wayAt(outline, [0, 200])).toEqual([1, 0]);
  expect(wayAt(outline, [190, 200])).toEqual([1, 0]);
  const [x, y] = wayAt(outline, [200, 200]);
  expect(x).toBeCloseTo(Math.SQRT1_2);
  expect(y).toBeCloseTo(-Math.SQRT1_2);
  const ends = outlineOf({ ...CIRCLE, kind: 'line' });
  expect(wayAt(ends, [-200, 0])).toEqual([1, 0]);
  expect(wayAt(ends, [200, 0])).toEqual([1, 0]);
  expect(wayAt({ line: [[0, 0]], isClosed: true }, [0, 0])).toEqual([1, 0]);
});

test('a shape lies down and stands up again', () => {
  const laid = { ...CIRCLE, ...tipped({ ...CIRCLE, turn: [0, 0, 30] }) };
  expect(laid.middle).toEqual([1000, 0, 100]);
  expect(placedAt(laid, [[0, 200]])[0][2]).toBe(100);
  expect(tipped(laid)).toEqual({ middle: [1000, 0, 300], turn: [0, 0, 30] });
});

test('copies of an item stand around it without touching each other', () => {
  const item: Item = {
    id: '3',
    kind: 'block',
    name: 'Wall',
    middle: [10, 20, 150],
    size: [20, 200, 300],
    turn: [0, 0, 90],
    axes: axesOf([0, 0, 90]),
    can_size: true,
    is_hidden: false,
    can_hide: true,
    change: null,
    mesh: null,
  };
  const ring = ringOf(item);
  const places = standing(ring).map(([middle]) => middle);
  expect(places).toHaveLength(8);
  const gap = Math.min(...places.map((it, i) => length(minus(it, places[(i + 1) % 8]))));
  expect(gap).toBeGreaterThan(200);
  expect(changeOf(ring)).toMatchObject({ of: { item: '3' } });
  expect(settled(ring, 5).thing?.of).toEqual({ change: 5 });
  expect(settled(CUBES, 5)).toBe(CUBES);
});
