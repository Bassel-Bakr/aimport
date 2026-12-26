import { describe, expect, test } from 'bun:test';

import {
  type Grid,
  type Raster,
  type Spot,
  boundsOf,
  cleaned,
  cutOut,
  cutOutPart,
  isSoft,
  silhouette,
  sortColours,
  spread,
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

/** Paints a red card on a white picture. */
const card = (x: number, y: number): number[] =>
  x > 12 && x < 28 && y > 5 && y < 35 ? [250, 20, 20, 255] : [255, 255, 255, 255];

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

  test('a part has the background of the whole picture', () => {
    const whole = rasterOf(40, card);
    const cutting = { whole, bare: cutOut(whole) };
    const corners: [Spot, Spot] = [
      [10, 10],
      [30, 30],
    ];
    const part = rasterOf(20, (x, y) => card(x + 10, y + 10));
    expect(boundsOf(silhouette(cutOutPart(part, { ...cutting, corners })))).toEqual([
      [3, 0],
      [18, 20],
    ]);
    const inner: [Spot, Spot] = [
      [15, 10],
      [25, 20],
    ];
    const inside = rasterOf(10, (x, y) => card(x + 15, y + 10));
    const { cells } = silhouette(cutOutPart(inside, { ...cutting, corners: inner }));
    expect(cells.includes(0)).toBe(false);
  });

  test('a photo has no background, because its border has many colours', () => {
    const photo = rasterOf(40, (x, y) => (y < 8 ? white : [y * 6, 20, x * 6, 255]));
    expect(sortColours(photo, 4, true).cells.includes(0)).toBe(false);
  });

  test('blends at an edge get no colour of their own', () => {
    const halves = rasterOf(40, (x) => (x < 19 ? red : x === 19 ? [135, 20, 135, 255] : blue));
    expect(sortColours(halves, 8, false).colours).toHaveLength(2);
  });

  test('a small spot gets its colour, but one that looks like another does not', () => {
    const face = rasterOf(60, (x, y) => {
      if (x > 20 && x < 26 && y > 20 && y < 26) return blue;
      return x < 30 ? white : [250, 252, 255, 255];
    });
    const { colours } = sortColours(face, 8, false);
    expect(colours).toHaveLength(2);
    expect(colours[1]).toBe('1414fa');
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

test('small spots join what is around them, and a colour that looks alike first', () => {
  const grid = gridOf('1111111', '1112333', '1111333', '1110333', '1111333');
  grid.colours[1] = '0808ff';
  const { cells } = cleaned(grid, 2);
  expect([cells[10], cells[24]]).toEqual([3, 1]);
  expect(cleaned(grid, 1).cells).toEqual(grid.cells);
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

test('only a picture with many soft colours and no holes is a photo', () => {
  const width = 64;
  const drawn = (colour: (x: number, y: number) => number[]): Raster => ({
    width,
    height: width,
    pixels: Array.from({ length: width * width }, (_, i) =>
      colour(i % width, Math.floor(i / width)),
    ).flat(),
  });
  expect(isSoft(drawn((x, y) => [x * 4, y * 4, 128, 255]))).toBeTrue();
  expect(isSoft(drawn((x, y) => [x * 4, y * 4, 128, x < 9 ? 0 : 255]))).toBeFalse();
  expect(isSoft(drawn((x) => (x < 20 ? [255, 0, 0, 255] : [0, 0, 255, 255])))).toBeFalse();
});
