import { describe, expect, test } from 'bun:test';

import type { Coat, Item } from './data';
import { type Frame, aimAt, coatsOf, middleOf, placeAt, roundTrip, strip } from './forming';
import type { Part, Spot } from './shape';
import { type Vec3, cross, dot, minus } from './vectors';

const FRAME: Frame = { middle: [500, 0, 100], yaw: 0, size: 10, centre: [2, 1] };

/** Two squares beside each other. */
const PARTS: Part[] = [
  { colour: 'ff0000', areas: [[square(0)]] },
  { colour: '0000ff', areas: [[square(2)]] },
];

/** Returns a square of two cells, clockwise. */
function square(x: number): Spot[] {
  return [
    [x, 0],
    [x + 2, 0],
    [x + 2, 2],
    [x, 2],
  ];
}

/** Returns where the triangles of a mesh face. */
const ways = ({ corners, triangles }: Coat): Vec3[] =>
  triangles.map(([a, b, c]) => cross(minus(corners[c], corners[a]), minus(corners[b], corners[a])));

/** Returns six times the space inside of meshes, which is only right if all sides face out. */
const inside = (coats: Coat[]): number =>
  coats
    .flatMap((coat) => coat.triangles.map((triangle) => triangle.map((i) => coat.corners[i])))
    .reduce((sum, [a, b, c]) => sum + dot(a, cross(c, b)), 0);

describe('meshes', () => {
  test('the top of a picture is up, and its right side is on the right', () => {
    expect(placeAt(FRAME, [0, 0])).toEqual([500, -20, 110]);
    expect(placeAt(FRAME, [4, 2])).toEqual([500, 20, 90]);
    const [x, y] = placeAt({ ...FRAME, yaw: Math.PI / 2 }, [4, 1]);
    expect(x).toBeCloseTo(480);
    expect(y).toBeCloseTo(0);
  });

  test('a front faces who looks at it', () => {
    const coats = coatsOf(PARTS, FRAME, 0);
    expect(coats.map(({ corners }) => corners.length)).toEqual([4, 4]);
    for (const way of coats.flatMap(ways)) expect(way[0]).toBeLessThan(0);
  });

  test('a thick shape is closed, without a wall between its colours', () => {
    const coats = coatsOf(PARTS, FRAME, 10);
    expect(coats.map(({ corners }) => corners.length)).toEqual([20, 20]);
    expect(inside(coats) / 6).toBeCloseTo(40 * 20 * 10, 6);
  });

  test('a strip faces who looks at it too', () => {
    const coat = strip(square(0), FRAME, 'ffffff', 4);
    expect(coat.corners).toHaveLength(16);
    for (const way of ways(coat)) expect(way[0]).toBeLessThan(0);
  });
});

describe('places', () => {
  const wall: Item = {
    id: '1',
    kind: 'block',
    name: 'Cube',
    middle: [510, 0, 0],
    size: [20, 2000, 1000],
    turn: [0, 0, 0],
    axes: [
      [1, 0, 0],
      [0, 1, 0],
      [0, 0, 1],
    ],
    can_size: true,
    is_hidden: false,
  };

  test('a shape is flat on a wall, also from the side', () => {
    const way: Vec3 = [Math.SQRT1_2, Math.SQRT1_2, 0];
    const aim = aimAt({ from: [0, 0, 0], way }, 500 * Math.SQRT2, wall, [0, 0, 0]);
    expect(aim.yaw).toBeCloseTo(0);
    expect(middleOf(aim, 100, 5)[0]).toBeCloseTo(495);
  });

  test('a shape stands on the ground and faces the player', () => {
    const ground = { ...wall, middle: [0, 0, -110] as Vec3, size: [2000, 2000, 20] as Vec3 };
    const way: Vec3 = [0, Math.SQRT1_2, -Math.SQRT1_2];
    const aim = aimAt({ from: [0, 0, 0], way }, 100 * Math.SQRT2, ground, [0, 0, 0]);
    expect(aim.yaw).toBeCloseTo(Math.PI / 2);
    expect(middleOf(aim, 60, 0)[2]).toBeCloseTo(-70);
  });
});

test('a line leads back the same way', () => {
  const line: Spot[] = [
    [0, 0],
    [1, 0],
    [1, 5],
  ];
  expect(roundTrip(line, true)).toEqual(line);
  expect(roundTrip(line, false)).toEqual([...line, [1, 0]]);
  expect(roundTrip([line[0], [4, 0]], false)).toHaveLength(4);
});
