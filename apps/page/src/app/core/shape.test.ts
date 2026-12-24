import { describe, expect, test } from 'bun:test';

import {
  type Grid,
  type Raster,
  type Spot,
  boundsOf,
  cut,
  outline,
  tour,
  partsOf,
  sortColours,
  spread,
  surface,
  thin,
} from './shape';

/** Makes a grid from rows of digits. */
function gridOf(...rows: string[]): Grid {
  const cells = Uint8Array.from(rows.join(''), Number);
  const colours = ['ff0000', '00ff00', '0000ff'];
  return { width: rows[0].length, height: rows.length, cells, colours };
}

/** Makes a picture whose cells have the colour that a function says. */
function rasterOf(size: number, colour: (x: number, y: number) => number[]): Raster {
  const cells = Array.from({ length: size * size }, (_, i) =>
    colour(i % size, Math.floor(i / size)),
  );
  return { width: size, height: size, pixels: cells.flat() };
}

/** Turns the name of an edge around. */
const back = (way: string): string => way.split('|').toReversed().join('|');

/** Returns the surface of all triangles of a grid, in cells. */
function covered(grid: Grid): number {
  const areas = partsOf(grid, 1).flatMap((part) => part.areas);
  return areas.reduce((sum, area) => {
    const [spots, triangles] = cut(area);
    const own = triangles.map((triangle) => surface(triangle.map((i) => spots[i])) / 2);
    return sum + own.reduce((a, b) => a + b, 0);
  }, 0);
}

describe('colours', () => {
  const [red, blue, white] = [
    [250, 20, 20, 255],
    [20, 20, 250, 255],
    [255, 255, 255, 255],
  ];

  test('the background goes, but not the same colour inside', () => {
    const ring = rasterOf(40, (x, y) => {
      const far = Math.hypot(x - 19.5, y - 19.5);
      return far > 16 || far < 7 ? white : red;
    });
    const grid = sortColours(ring, 4, true);
    expect(grid.cells[0]).toBe(0);
    expect(grid.cells[20 * 40 + 20]).toBeGreaterThan(0);
    expect(grid.colours).toHaveLength(2);
    expect(sortColours(ring, 4, false).cells[0]).toBeGreaterThan(0);
  });

  test('blends at an edge get no colour of their own', () => {
    const halves = rasterOf(40, (x) => (x < 19 ? red : x === 19 ? [135, 20, 135, 255] : blue));
    expect(sortColours(halves, 8, false).colours).toHaveLength(2);
  });

  test('there are never more than wanted', () => {
    const stripes = rasterOf(40, (x) => [Math.floor(x / 5) * 36, 0, 0, 255]);
    expect(sortColours(stripes, 3, false).colours.length).toBeLessThanOrEqual(3);
    expect(sortColours(stripes, 0, false).colours).toHaveLength(0);
  });

  test('what is transparent does not count', () => {
    const half = rasterOf(20, (x) => (x < 10 ? [0, 0, 0, 0] : red));
    const { cells } = sortColours(half, 4, true);
    expect([cells[0], cells[15]]).toEqual([0, 1]);
  });
});

describe('areas', () => {
  test('a square has four corners', () => {
    const [part] = partsOf(gridOf('0000', '0110', '0110', '0000'), 1);
    expect(part.areas).toHaveLength(1);
    expect(part.areas[0][0].toSorted((a, b) => a[0] - b[0] || a[1] - b[1])).toEqual([
      [1, 1],
      [1, 3],
      [3, 1],
      [3, 3],
    ]);
  });

  test('a hole belongs to what is around it', () => {
    const [edge, gap, spot] = ['11111111', '10000001', '10022001'];
    const grid = gridOf(edge, gap, gap, spot, spot, gap, gap, edge);
    const [ring, dot] = partsOf(grid, 1);
    expect(ring.areas[0]).toHaveLength(2);
    expect(dot.areas[0]).toHaveLength(1);
    expect(covered(grid)).toBe(32);
  });

  test('pieces that only touch at a corner stay apart', () => {
    const grid = gridOf('1100', '1100', '0011', '0011');
    expect(partsOf(grid, 1)[0].areas).toHaveLength(2);
    expect(covered(grid)).toBe(8);
  });

  test('neighbours share their border, so there is no gap and nothing overlaps', () => {
    const size = 60;
    const cells = Uint8Array.from({ length: size * size }, (_, i) => {
      const [x, y] = [i % size, Math.floor(i / size)];
      if (Math.hypot(x - 30, y - 30) > 27) return 0;
      return y > 30 + 8 * Math.sin(x / 6) ? 1 : x > 30 ? 2 : 3;
    });
    const grid = { width: size, height: size, cells, colours: ['a', 'b', 'c'] };
    for (const detail of [1, 0.5, 0]) {
      const areas = partsOf(grid, detail).flatMap((part) => part.areas);
      const ways = areas
        .flat()
        .flatMap((ring) => ring.map((spot, i) => [spot, ring[(i + 1) % ring.length]].join('|')));
      const outer = ways.filter((way) => !ways.includes(back(way)));
      const edge = outer.map((way) => way.split('|').map((it) => it.split(',').map(Number)));
      const total = edge.reduce((sum, [a, b]) => sum + a[0] * b[1] - b[0] * a[1], 0);
      const own = areas.flat().reduce((sum, ring) => sum + surface(ring), 0);
      expect(own).toBeCloseTo(total, 6);
      for (const [a, b] of edge) {
        for (const [x, y] of [a, b]) expect(Math.hypot(x - 30, y - 30)).toBeGreaterThan(20);
      }
    }
  });

  test('a tour goes around each part and on to the nearest one', () => {
    const size = 90;
    const cells = Uint8Array.from({ length: size * size }, (_, i) =>
      i % 30 < 20 && Math.floor(i / size) > 9 && Math.floor(i / size) < 40 ? 1 : 0,
    );
    const way = tour({ width: size, height: size, cells, colours: ['a'] }, 0.6);
    const parts = way.map(([x]) => Math.floor(x / 30));
    expect(parts).toEqual([0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2]);
    expect(way[4]).toEqual(way[0]);
    expect(way[5][0] - way[4][0]).toBeLessThanOrEqual(30);
  });

  test('less detail needs fewer points', () => {
    const size = 100;
    const cells = Uint8Array.from({ length: size * size }, (_, i) =>
      Math.hypot((i % size) - 50, Math.floor(i / size) - 50) < 45 ? 1 : 0,
    );
    const grid = { width: size, height: size, cells, colours: ['a'] };
    const counts = [1, 0.5, 0].map((detail) => outline(grid, detail).length);
    expect(counts[0]).toBeGreaterThan(counts[2]);
    expect(counts).toEqual(counts.toSorted((a, b) => b - a));
    expect(counts[2]).toBeGreaterThan(3);
  });
});

test('straight lines need two points', () => {
  const line: Spot[] = [
    [0, 0],
    [1, 0.1],
    [2, 0],
    [2, 5],
  ];
  expect(thin(line, 0.5)).toEqual([
    [0, 0],
    [2, 0],
    [2, 5],
  ]);
});

test('places are as far apart as wanted and inside', () => {
  const size = 50;
  const cells = new Uint8Array(size * size).fill(1);
  const places = spread({ width: size, height: size, cells, colours: ['a'] }, 10);
  expect(places.length).toBeGreaterThan(20);
  for (const [i, a] of places.entries()) {
    for (const b of places.slice(0, i)) {
      expect(Math.hypot(a[0] - b[0], a[1] - b[1])).toBeGreaterThan(9.99);
    }
  }
});

test('the box is around everything', () => {
  expect(boundsOf(gridOf('0000', '0110', '0000'))).toEqual([
    [1, 1],
    [3, 2],
  ]);
});
