import { describe, expect, test } from 'bun:test';

import type { Coat, Item } from './data';
import {
  type Frame,
  aimAt,
  boxAround,
  carried,
  coatsOf,
  inFrontOf,
  inPlaceOf,
  middleOf,
  photoCoats,
  placeAt,
  roundTrip,
  sideOf,
  strip,
  upright,
} from './forming';
import type { Part, Spot } from './shape';
import { type Vec3, cross, dot, minus } from './vectors';

const FRAME: Frame = { middle: [500, 0, 100], yaw: 0, size: 10, centre: [2, 1] };

/** Two squares beside each other. */
const PARTS: Part[] = [
  { colour: 'ff0000', areas: [[square(0)]], levels: [0] },
  { colour: '0000ff', areas: [[square(2)]], levels: [0] },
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

  test('layers are before each other, but all of them are flat', () => {
    const [back, front] = PARTS;
    const coats = coatsOf([back, { ...front, levels: [2] }], FRAME, 0);
    const [far, near] = coats.map(({ corners }) => corners[0][0]);
    expect(far).toBe(500);
    expect(far - near).toBeCloseTo(40 * 8e-4);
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

test('a photo has its light, and its dots are just before its triangles', () => {
  const photo = {
    width: 2,
    height: 1,
    vertices: 6,
    layers: [
      {
        colour: 'ff8800',
        spots: [0, 0, 2, 0, 2, 1, 1, 0, 1.5, 0.5, 0.5, 0.5],
        light: [90, 100, 110, 120, 120, 120],
        index: [0, 1, 2, 3, 4, 5],
        first: 3,
      },
      { colour: '000000', spots: [], light: [], index: [], first: 0 },
    ],
  };
  const coats = photoCoats(photo, FRAME, 2);
  expect(coats).toHaveLength(1);
  const [{ corners, light, triangles }] = coats;
  expect(light).toEqual([90, 100, 110, 120, 120, 120]);
  expect(corners.slice(0, 2)).toEqual([placeAt(FRAME, [0, 0]), placeAt(FRAME, [4, 0])]);
  for (const [ahead] of corners.slice(3)) expect(500 - ahead).toBeCloseTo(0.02, 5);
  expect(triangles).toEqual([
    [0, 2, 1],
    [3, 5, 4],
  ]);
  for (const [ahead] of ways(coats[0])) expect(ahead).toBeLessThan(0);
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
    can_hide: true,
    change: null,
    mesh: null,
  };

  test('a wall shows the side that faces the player', () => {
    const side = sideOf(wall, [0, 0, 0]);
    expect(side?.wall).toEqual([2000, 1000]);
    expect(side?.aim.place).toEqual([500, 0, 0]);
    expect(side?.aim.yaw).toBeCloseTo(0);
    expect(sideOf({ ...wall, middle: [0, 0, -510], size: [2000, 2000, 20] }, [0, 0, 0])).toBeNull();
  });

  test('a shape stays where somebody has put it', () => {
    const old = { middle: [500, 0, 50] as Vec3, size: [0, 200, 100] as Vec3 };
    const item: Item = {
      ...wall,
      middle: [0, 300, 80],
      size: [0, 400, 100],
      turn: [0, 0, 90],
      axes: [
        [0, 1, 0],
        [-1, 0, 0],
        [0, 0, 1],
      ],
    };
    expect(carried(item, old, old.middle)).toEqual(item.middle);
    expect(carried(item, old, [500, 100, 100])).toEqual([-200, 300, 130]);
    const wider = { middle: [500, 0, 60] as Vec3, size: [0, 300, 120] as Vec3 };
    expect(inPlaceOf(item, old, wider)).toEqual([[0, 300, 90], [0, 600, 120], item.turn]);
  });

  test('a shape that comes here is upright and as large as before', () => {
    const old = { middle: [500, 0, 50] as Vec3, size: [0, 200, 100] as Vec3 };
    const item: Item = { ...wall, middle: [1, 2, 3], size: [0, 400, 300], turn: [0, 0, 90] };
    const box = { middle: [0, 800, 50] as Vec3, size: [200, 0, 100] as Vec3 };
    const here = upright(item, old, box, true);
    expect(here.size).toEqual([400, 0, 300]);
    expect(here.middle).toEqual([0, 800, 150]);
    expect(here.turn).toEqual([0, 0, 0]);
    expect(upright(item, old, box, false).middle).toEqual(box.middle);
  });

  test('a mesh comes in front of a wall or onto the ground', () => {
    const aim = { place: [500, 0, 0] as Vec3, yaw: 0, isTop: false };
    expect(inFrontOf({ ...wall, size: [20, 200, 100] }, aim)[0]).toBeCloseTo(485);
    const ground = inFrontOf({ ...wall, size: [20, 200, 100] }, { ...aim, isTop: true });
    expect(ground).toEqual([500, 0, 50]);
  });

  test('a box is around all colours', () => {
    const box = boxAround(coatsOf(PARTS, FRAME, 10));
    expect(box?.size).toEqual([10, 40, 20]);
    expect(boxAround([])).toBeNull();
  });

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
