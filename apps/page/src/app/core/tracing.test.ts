import { describe, expect, test } from 'bun:test';

import { type Area, type Grid, type Part, type Spot, cut, surface } from './shape';
import { FINEST, Tracing, closest, outline, thinner, toleranceOf, tour } from './tracing';

/** Makes a grid from rows of digits. */
function gridOf(...rows: string[]): Grid {
  const cells = Uint8Array.from(rows.join(''), Number);
  const colours = ['ff0000', '00ff00', '0000ff'];
  return { width: rows[0].length, height: rows.length, cells, colours };
}

/** Makes a square grid whose cells have the colour that a function says. */
const drawn = (size: number, colour: (x: number, y: number) => number): Grid => ({
  width: size,
  height: size,
  cells: Uint8Array.from({ length: size * size }, (_, i) => colour(i % size, Math.floor(i / size))),
  colours: ['ff0000', '00ff00', '0000ff'],
});

/** A disc with three colours, whose borders meet in it. */
const DISC = drawn(60, (x, y) => {
  if (Math.hypot(x - 30, y - 30) > 27) return 0;
  return y > 30 + 8 * Math.sin(x / 6) ? 1 : x > 30 ? 2 : 3;
});

/** Turns the name of an edge around. */
const back = (way: string): string => way.split('|').toReversed().join('|');

/** Returns all areas. */
const areasOf = (parts: Part[]): Area[] => parts.flatMap(({ areas }) => areas);

/** Returns the surface of the triangles of an area. */
function sizeOf(area: Area): number {
  const [spots, triangles] = cut(area);
  return triangles.reduce((sum, it) => sum + surface(it.map((i) => spots[i])) / 2, 0);
}

/** Counts the points of all areas. */
const pointsOf = (parts: Part[]): number =>
  areasOf(parts).reduce((sum, area) => sum + area.flat().length, 0);

/** Tells whether a place is in an area. */
const isIn = (area: Area, [x, y]: Spot): boolean =>
  area.reduce((is, ring) => {
    const crossed = ring.filter(([a, b], i) => {
      const [c, d] = ring[(i + 1) % ring.length];
      return b > y !== d > y && x < a + ((c - a) * (y - b)) / (d - b);
    });
    return crossed.length % 2 ? !is : is;
  }, false);

/** Returns the colour that somebody sees at a place. */
function seenAt(parts: Part[], spot: Spot): string | undefined {
  const all = parts.flatMap(({ colour, areas, levels }) =>
    areas.map((area, i) => ({ colour, area, level: levels[i] })),
  );
  const there = all.filter(({ area }) => isIn(area, spot));
  return there.toSorted((a, b) => b.level - a.level).at(0)?.colour;
}

describe('thick shapes', () => {
  test('a square has four corners', () => {
    const [part] = new Tracing(gridOf('0000', '0110', '0110', '0000'), true).parts(FINEST);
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
    const parts = new Tracing(gridOf(edge, gap, gap, spot, spot, gap, gap, edge), true);
    const [ring, dot] = parts.parts(FINEST);
    expect(ring.areas[0]).toHaveLength(2);
    expect(dot.areas[0]).toHaveLength(1);
    expect(sizeOf(ring.areas[0]) + sizeOf(dot.areas[0])).toBe(32);
  });

  test('pieces that only touch at a corner stay apart', () => {
    const [part] = new Tracing(gridOf('1100', '1100', '0011', '0011'), true).parts(FINEST);
    expect(part.areas.map(sizeOf)).toEqual([4, 4]);
  });

  test('neighbours share their border, so there is no gap and nothing overlaps', () => {
    const tracing = new Tracing(DISC, true);
    for (const tolerance of [FINEST, 2, 6]) {
      const areas = areasOf(tracing.parts(tolerance));
      const ways = areas
        .flat()
        .flatMap((ring) => ring.map((spot, i) => [spot, ring[(i + 1) % ring.length]].join('|')));
      const outer = ways.filter((way) => !ways.includes(back(way)));
      const edge = outer.map((way) => way.split('|').map((it) => it.split(',').map(Number)));
      const total = edge.reduce((sum, [a, b]) => sum + a[0] * b[1] - b[0] * a[1], 0);
      const own = areas.flat().reduce((sum, ring) => sum + surface(ring), 0);
      expect(own).toBeCloseTo(total, 6);
      for (const [x, y] of edge.flat()) expect(Math.hypot(x - 30, y - 30)).toBeGreaterThan(20);
    }
  });
});

describe('layers', () => {
  test('a spot lies in front of what is around it, which has no hole', () => {
    const rows = ['11111111', '11111111', '11133111', '11133111', '11111111', '11111111'];
    const parts = new Tracing(gridOf(...rows), false).parts(FINEST);
    expect(parts.map(({ levels }) => levels)).toEqual([[0], [1]]);
    expect(pointsOf(parts)).toBe(8);
    expect(sizeOf(parts[0].areas[0])).toBe(48);
  });

  test('somebody sees the same colours as without them, with fewer points', () => {
    const grid = drawn(60, (x, y) =>
      Math.hypot(x - 42, y - 20) < 6 ? 1 : DISC.cells[y * DISC.width + x],
    );
    const [flat, thick] = [new Tracing(grid, false), new Tracing(grid, true)];
    const [layers, holes] = [flat.parts(FINEST), thick.parts(FINEST)];
    expect(pointsOf(layers)).toBeLessThan(pointsOf(holes));
    for (let cell = 0; cell < grid.cells.length; cell += 7) {
      const spot: Spot = [(cell % 60) + 0.51, Math.floor(cell / 60) + 0.47];
      expect(seenAt(layers, spot)).toBe(seenAt(holes, spot));
    }
  });
});

describe('numbers', () => {
  test('there are never more vertices than wanted, and more of them come closer', () => {
    const tracing = new Tracing(DISC, false);
    const all = [200, 40, 20].map((most) => {
      const tolerance = tracing.within(most);
      expect(tracing.count(tolerance)).toBeLessThanOrEqual(most);
      expect(pointsOf(tracing.parts(tolerance))).toBeLessThanOrEqual(most);
      return tolerance;
    });
    expect(all).toEqual(all.toSorted((a, b) => a - b));
    expect(all[2]).toBeGreaterThan(all[0]);
  });

  test('a thickness takes a back and sides', () => {
    const square = gridOf('0000', '0110', '0110', '0000');
    expect(new Tracing(square, false).count(FINEST)).toBe(4);
    expect(new Tracing(square, true).count(FINEST)).toBe(24);
  });

  test('a line has at most as many turns as wanted', () => {
    const tracing = new Tracing(DISC, false);
    const line = closest(12, DISC, (tolerance) => outline(tracing, tolerance));
    expect(line.length).toBeLessThanOrEqual(12);
    expect(line.length).toBeGreaterThan(3);
  });

  test('a detail in percent stands for a distance', () => {
    expect(toleranceOf(100, { ...DISC, width: 512 })).toBeCloseTo(FINEST);
    expect(toleranceOf(0, { ...DISC, width: 512 })).toBeCloseTo(11.8);
  });
});

test('a tour goes around each part and on to the nearest one', () => {
  const grid = drawn(90, (x, y) => (x % 30 < 20 && y > 9 && y < 40 ? 1 : 0));
  const way = tour(new Tracing(grid, false), 2);
  const parts = way.map(([x]) => Math.floor(x / 30));
  expect(parts).toEqual([0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2]);
  expect(way[4]).toEqual(way[0]);
  expect(way[5][0] - way[4][0]).toBeLessThanOrEqual(30);
});

test('straight lines need two points', () => {
  const line: Spot[] = [
    [0, 0],
    [1, 0.1],
    [2, 0],
    [2, 5],
  ];
  expect(thinner(line)(0.5)).toEqual([
    [0, 0],
    [2, 0],
    [2, 5],
  ]);
});
