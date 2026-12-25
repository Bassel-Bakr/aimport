import { describe, expect, test } from 'bun:test';

import type { Raster } from '../shape';
import { Dice } from './dice';
import { type Rgb, pictureFrom } from './light';
import { type Mosaic, Mosaics } from './mosaic';
import type { Ask } from './search';
import { ACROSS, COLUMNS, DOWN, HIGH, ROWS, Signer, WIDE, type Written } from './signs';
import { Workbench } from './work';

/** Makes a picture from a function of the place. Cells without a colour are transparent. */
function pictureOf(
  width: number,
  height: number,
  colour: (x: number, y: number) => Rgb | null,
): Raster {
  const pixels = Array.from({ length: width * height }, (_, i) => {
    const own = colour(i % width, Math.floor(i / width));
    return own ? [...own, 255] : [0, 0, 0, 0];
  });
  return { width, height, pixels: pixels.flat() };
}

/** An even sky over a chequered ground. */
const FIELD = pictureOf(192, 96, (x, y) =>
  y < 60 ? [90, 150, 210] : (x >> 1) % 2 === (y >> 1) % 2 ? [30, 90, 20] : [180, 170, 60],
);

/** A ring on nothing. */
const RING = pictureOf(96, 96, (x, y) =>
  Math.abs(Math.hypot(x - 48, y - 48) - 34) < 8 ? [250, 120, 0] : null,
);

/** Returns what places labels on a picture. */
const signerOf = (raster: Raster): Signer =>
  new Signer(
    pictureFrom(raster),
    Uint8Array.from({ length: raster.width * raster.height }, (_, i) =>
      Number(raster.pixels[i * 4 + 3] > 0),
    ),
  );

/** Returns the mean of some numbers. */
const mean = (all: number[]): number => all.reduce((a, b) => a + b, 0) / all.length;

/** Returns the ends of all signs of a label. */
function barsOf({ text, middle: [x, y], size }: Written): [number, number, number, number][] {
  const lines = text.split('\n');
  const wide = Math.max(...lines.map((line) => line.length));
  return lines.flatMap((line, row) =>
    Array.from(line).flatMap((sign, column): [number, number, number, number][] => {
      if (sign !== '|') return [];
      const u = x + (column - (wide - 1) / 2) * ACROSS * size[0];
      const v = y + (row - (lines.length - 1) / 2) * DOWN * size[1];
      const [half, high] = [(WIDE / 2) * size[0], (HIGH / 2) * size[1]];
      return [[u - half, u + half, v - high, v + high]];
    }),
  );
}

describe('labels', () => {
  test('are at most as many as somebody wants, and more of them come closer', () => {
    const costs = [5, 20, 80].map((most) => {
      const signer = signerOf(FIELD);
      signer.place(most);
      expect(signer.signs.length).toBeLessThanOrEqual(most);
      expect(signer.signs.length).toBeGreaterThan(most * 0.9);
      return signer.total;
    });
    expect(costs).toEqual(costs.toSorted((a, b) => b - a));
    expect(costs[2]).toBeLessThan(costs[0] / 2);
  });

  test('are large in even areas and small for details', () => {
    const signer = signerOf(FIELD);
    signer.place(80);
    const levels = (isSky: boolean): number[] =>
      signer.signs
        .filter(({ level, top }) => (top + 1) * 2 ** level < 60 === isSky)
        .map(({ level }) => level);
    expect(mean(levels(true))).toBeGreaterThan(mean(levels(false)));
  });

  test('know what they changed', () => {
    const signer = signerOf(FIELD);
    signer.place(40);
    const { signs, cost } = signer.version();
    const other = signerOf(FIELD);
    other.load(signs);
    expect(other.total).toBeCloseTo(cost, 0);
  });

  test('leave out what is transparent', () => {
    const signer = signerOf(RING);
    signer.place(200);
    const seen = [...signer.owners.keys()].filter((at) => signer.owners[at] >= 0);
    const wrong = seen.filter((at) => !RING.pixels[at * 4 + 3]);
    expect(seen.length).toBeGreaterThan(2000);
    expect(wrong.length).toBeLessThan(seen.length / 10);
  });
});

describe('the texts of labels', () => {
  const signer = signerOf(FIELD);
  signer.place(60);
  const all = signer.write();

  test('are short enough for the game and have no empty edge', () => {
    for (const { text, colour } of all) {
      const lines = text.split('\n');
      expect(text.length).toBeLessThanOrEqual((COLUMNS + 1) * ROWS - 1);
      expect(new Set(lines.map((line) => line.length)).size).toBe(1);
      expect(lines[0]).toContain('|');
      expect(lines.at(-1)).toContain('|');
      expect(colour).toMatch(/^[\da-f]{6}$/u);
    }
  });

  test('show the same as the labels', () => {
    const { width, height } = FIELD;
    const seen = Array.from({ length: width * height }, (): string | null => null);
    for (const label of all) {
      for (const [left, right, top, bottom] of barsOf(label)) {
        for (let y = Math.max(0, Math.ceil(top - 0.5)); y + 0.5 < bottom && y < height; y++) {
          for (let x = Math.max(0, Math.ceil(left - 0.5)); x + 0.5 < right && x < width; x++) {
            seen[y * width + x] = label.colour;
          }
        }
      }
    }
    const wrong = seen.filter((colour, at) => (colour === null) !== signer.owners[at] < 0);
    expect(wrong.length).toBeLessThan(seen.length / 100);
  });

  test('end where the picture ends', () => {
    const bars = all.flatMap(barsOf);
    expect(Math.min(...bars.map(([left]) => left))).toBeGreaterThan(-0.001);
    expect(Math.max(...bars.map(([, right]) => right))).toBeLessThan(FIELD.width + 0.001);
    expect(Math.min(...bars.map(([, , top]) => top))).toBeGreaterThan(-0.001);
    expect(Math.max(...bars.map(([, , , bottom]) => bottom))).toBeLessThan(FIELD.height + 0.001);
  });

  test('are before those that they cover', () => {
    const bars = all.map(barsOf);
    for (const [i, { layer }] of all.entries()) {
      for (const [k, other] of all.slice(0, i).entries()) {
        const covers = bars[i].some(([left, right, top, bottom]) =>
          bars[k].some(([l, r, t, b]) => left < r && l < right && top < b && t < bottom),
        );
        if (covers) expect(layer).toBeGreaterThan(other.layer);
      }
    }
  });
});

test('a new version is at least as close as the one that it comes from', () => {
  const signer = signerOf(FIELD);
  signer.place(30);
  const one = signer.version();
  signer.breed(one, null, 150, 30, new Dice(3));
  const other = signer.version();
  expect(other.cost).toBeLessThanOrEqual(one.cost * 1.001);
  signer.breed(one, other, 150, 30, new Dice(4));
  expect(signer.signs.length).toBeLessThanOrEqual(30);
});

test('the search for labels goes on until it is stopped, and only tells about better ones', async () => {
  const crew = Array.from({ length: 2 }, () => {
    const bench = new Workbench();
    return (async (task) => {
      await new Promise((resolve) => setTimeout(resolve));
      return bench.work(task.do === 'breed' ? { ...task, time: 60 } : task);
    }) as Ask;
  });
  const all: Mosaic[] = [];
  const search = new Mosaics(crew, { raster: FIELD, labels: 30 }, (found) => all.push(found));
  await search.start();
  expect(all.map(({ isEvolved }) => isEvolved)).toEqual([false]);
  setTimeout(() => search.stop(), 600);
  await search.enhance();
  const scores = all.map(({ look }) => look.score);
  expect(scores).toEqual(scores.toSorted((a, b) => b - a));
  expect(all.every(({ labels }) => labels.length <= 30)).toBeTrue();
});
