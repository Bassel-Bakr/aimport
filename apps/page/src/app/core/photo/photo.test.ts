import { describe, expect, test } from 'bun:test';

import type { Light } from '../data';
import type { Raster } from '../shape';
import type { Vec3 } from '../vectors';
import { Dice } from './dice';
import { Dotter } from './dots';
import { type Rgb, Shades, linear, nameOf, pictureFrom, seen, written } from './light';
import { Mesh } from './mesh';
import { Painter, type Part } from './painter';
import { draw, lookAt, photoOf } from './photo';
import { Queue } from './queue';
import { type Ask, type Found, Search } from './search';
import { Palettes } from './tints';
import { Workbench } from './work';

/** A light that gets brighter from straight ahead to the sun. */
const LIGHT: Light = {
  step: 5,
  shades: Array.from({ length: 28 }, (_, i): Vec3 => {
    const value = 0.15 + Math.max(0, i - 8) * 0.18;
    return [value, value, value];
  }),
  mix: [
    [1, 0, 0],
    [0, 1, 0],
    [0, 0, 1],
  ],
  power: 1.4,
  top: 1,
};

/** Makes a picture from a function of the place, whose colours are from 0 to 255. */
function pictureOf(width: number, height: number, colour: (x: number, y: number) => Rgb): Raster {
  const pixels = Array.from({ length: width * height }, (_, i) => [
    ...colour(i % width, Math.floor(i / width)).map(Math.round),
    255,
  ]);
  return { width, height, pixels: pixels.flat() };
}

/** A soft sky over dark water, with a bright disc. */
const LAKE = pictureOf(96, 64, (x, y) => {
  if (Math.hypot(x - 60, y - 20) < 9) return [240, 230, 200];
  return y < 34 ? [90 + x / 2, 140 + y, 190] : [20, 60 + y / 2, 70 + x / 3];
});

/** Its tints. */
const TINTS: Rgb[] = [
  [0.3, 0.6, 1],
  [0.05, 0.4, 0.5],
  [1, 0.9, 0.7],
];

/** Returns twice the surface of the triangles that are no dots. */
function sizeOf({ spots, index }: Part, first = Infinity): number {
  let sum = 0;
  for (let i = 0; i < index.length; i += 3) {
    if (index[i] >= first) continue;
    const [a, b, c] = index
      .slice(i, i + 3)
      .map((at): [number, number] => [spots[at * 2], spots[at * 2 + 1]]);
    const size = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    expect(size).toBeGreaterThanOrEqual(0);
    sum += size;
  }
  return sum;
}

/** Tells for each edge of a mesh that the triangle behind it knows it too. */
function expectWhole(mesh: Mesh): void {
  let sum = 0;
  for (let at = 0; at < mesh.triangles; at++) {
    const [a, b, c] = mesh.corners.subarray(at * 3, at * 3 + 3);
    expect(mesh.cross(a, b, c)).toBeGreaterThanOrEqual(0);
    sum += mesh.cross(a, b, c);
    for (let edge = 0; edge < 3; edge++) {
      const other = mesh.beside[at * 3 + edge];
      if (other >= 0) expect(mesh.beside[other * 3 + mesh.side(other, at)]).toBe(at);
    }
  }
  expect(sum).toBe(2 * mesh.width * mesh.height);
}

describe('light', () => {
  test('goes from numbers of a colour to amounts and back', () => {
    for (const value of [0, 8, 77, 255]) expect(written(linear(value))).toBeCloseTo(value, 3);
    expect(nameOf([1, 0, linear(136)])).toBe('ff0088');
  });

  test('makes a tint brighter towards the sun', () => {
    const [dark, bright] = [60, 120].map((angle) => seen(LIGHT, [1, 0.5, 0.1], angle));
    dark.forEach((value, c) => expect(value).toBeLessThan(bright[c]));
  });

  test('shows white behind what is transparent', () => {
    const { light } = pictureFrom({ width: 1, height: 1, pixels: [0, 0, 0, 0] });
    expect([...light]).toEqual([1, 1, 1]);
  });
});

test('a queue has the thing with the largest number first', () => {
  const numbers = Float64Array.from([3, 9, 1, 7, 5]);
  const queue = new Queue(numbers, 4);
  queue.put(4);
  expect(queue.first()).toBe(1);
  numbers[1] = 0;
  queue.put(1);
  expect(queue.first()).toBe(3);
  numbers[2] = 8;
  queue.put(2);
  expect(queue.first()).toBe(2);
});

describe('a mesh', () => {
  const dice = new Dice(3);
  const places = Array.from({ length: 300 }, (): [number, number] => [
    dice.below(81),
    dice.below(41),
  ]);

  test('covers the rectangle exactly once, however many points it has', () => {
    const mesh = new Mesh(80, 40, 400);
    mesh.add(places);
    expect(mesh.points).toBeGreaterThan(200);
    expectWhole(mesh);
  });

  test('stays whole when edges flip', () => {
    const mesh = new Mesh(80, 40, 400);
    mesh.add(places);
    for (let i = 0; i < 2000; i++) {
      const [at, edge] = [dice.below(mesh.triangles), dice.below(3)];
      if (mesh.beside[at * 3 + edge] < 0) continue;
      const [a, b, c, d] = mesh.around(at, edge);
      if (mesh.cross(c, a, d) > 0 && mesh.cross(c, d, b) > 0) mesh.flip(at, edge);
    }
    expectWhole(mesh);
  });

  test('is the same after it was sent somewhere', () => {
    const mesh = new Mesh(80, 40, 400);
    mesh.add(places);
    const copy = Mesh.of(80, 40, 400, mesh.net());
    expect(copy.beside.slice(0, copy.triangles * 3)).toEqual(
      mesh.beside.slice(0, mesh.triangles * 3),
    );
  });
});

describe('a painter', () => {
  const picture = pictureFrom(LAKE);
  const shades = new Shades(LIGHT, TINTS);

  test('keeps to the number of vertices and leaves no gap', () => {
    for (const most of [60, 200, 900]) {
      const painter = new Painter(picture, shades, most);
      const { vertices } = painter.first();
      const parts = painter.parts();
      expect(vertices).toBeLessThanOrEqual(most * 1.05);
      expect(parts.reduce((sum, { light }) => sum + light.length, 0)).toBe(vertices);
      expect(parts.reduce((sum, part) => sum + sizeOf(part), 0)).toBe(2 * 96 * 64);
    }
  });

  test('comes closer with more vertices, and by its search', () => {
    const [few, many] = [60, 400].map((most) => new Painter(picture, shades, most).first());
    expect(many.cost).toBeLessThan(few.cost);
    const painter = new Painter(picture, shades, 60);
    const better = painter.polish(few, 60, new Dice(1));
    expect(better.cost).toBeLessThan(few.cost);
    const child = painter.cross(better, few, 60, new Dice(2));
    expect(child.cost).toBeLessThan(few.cost * 1.2);
    expect(painter.parts().reduce((sum, part) => sum + sizeOf(part), 0)).toBe(2 * 96 * 64);
  });
});

describe('dots', () => {
  const picture = pictureFrom(LAKE);
  const shades = new Shades(LIGHT, TINTS);
  const painter = new Painter(picture, shades, 40);
  painter.first();
  const parts = painter.parts();
  const plain = photoOf(picture, parts, { size: 1, all: [] }, shades);
  const dotter = new Dotter(picture, draw(plain, shades, 1), shades);

  test('are at most as many as asked for, and stay in the picture', () => {
    for (const isEven of [true, false]) {
      const dots = dotter.place({ isEven, size: 2, calm: 0.3 }, 50);
      expect(dots.all.length).toBeGreaterThan(0);
      expect(dots.all.length).toBeLessThanOrEqual(50);
      const photo = photoOf(picture, parts, dots, shades);
      expect(photo.vertices).toBe(plain.vertices + dots.all.length * 3);
      for (const { spots } of photo.layers) {
        spots.forEach((value, i) => {
          expect(value).toBeGreaterThanOrEqual(0);
          expect(value).toBeLessThanOrEqual(i % 2 ? 64 : 96);
        });
      }
    }
  });

  test('face the same way as all other triangles', () => {
    const dots = dotter.place({ isEven: false, size: 2, calm: 0.3 }, 50);
    const { layers } = photoOf(picture, parts, dots, shades);
    layers.forEach((layer) => sizeOf(layer));
    expect(layers.reduce((sum, layer) => sum + sizeOf(layer, layer.first), 0)).toBe(2 * 96 * 64);
  });

  test('are drawn before the triangles', () => {
    const dots = { size: 8, all: [[2, 2, 2, 150]] as [number, number, number, number][] };
    const shown = draw(photoOf(picture, parts, dots, shades), shades, 1);
    const at = (20 * 96 + 20) * 3;
    const wanted = shades.light.slice(shades.at(2, 150), shades.at(2, 150) + 3);
    expect(shown.slice(at, at + 3)).toEqual(wanted);
  });
});

test('a photo that is closer has a better score', () => {
  const picture = pictureFrom(LAKE);
  const shades = new Shades(LIGHT, TINTS);
  const scores = [10, 100, 800].map((most) => {
    const painter = new Painter(picture, shades, most);
    painter.first();
    const photo = photoOf(picture, painter.parts(), { size: 1, all: [] }, shades);
    return lookAt(photo, picture, shades).score;
  });
  expect(scores).toEqual(scores.toSorted((a, b) => b - a));
});

test('the search for tints only gets better', () => {
  const palettes = new Palettes(pictureFrom(LAKE), LIGHT, 0.2);
  const first = palettes.first(3);
  expect(first).toHaveLength(3);
  const picture = pictureFrom(LAKE);
  const cost = (tints: Rgb[]): number =>
    new Painter(picture, new Shades(LIGHT, tints), 300).first().cost;
  expect(cost(palettes.evolve(first, 80, new Dice(1)))).toBeLessThan(cost(first) * 1.1);
});

/** Makes workers that are not in the background. */
const crewOf = (count: number): Ask[] =>
  Array.from({ length: count }, () => {
    const bench = new Workbench();
    return (async (task) => {
      await new Promise((resolve) => setTimeout(resolve));
      return bench.work(task);
    }) as Ask;
  });

describe('the whole search', () => {
  const wish = { raster: LAKE, light: LIGHT, tints: 3, vertices: 300 };

  test('finds a photo without the genetic search', async () => {
    const all: Found[] = [];
    await new Search(crewOf(2), wish, (found) => all.push(found)).start();
    expect(all.length).toBeGreaterThan(0);
    for (const { photo, isEvolved } of all) {
      expect(isEvolved).toBeFalse();
      expect(photo.vertices).toBeLessThanOrEqual(315);
    }
  });

  test('goes on until it is stopped, and only tells about better photos', async () => {
    const all: Found[] = [];
    const search = new Search(crewOf(2), wish, (found) => all.push(found));
    await search.start();
    const first = all.length;
    setTimeout(() => search.stop(), 700);
    await search.enhance();
    const scores = all.map(({ look }) => look.score);
    expect(scores).toEqual(scores.toSorted((a, b) => b - a));
    expect(all.slice(first).every(({ isEvolved }) => isEvolved)).toBeTrue();
  });
});
