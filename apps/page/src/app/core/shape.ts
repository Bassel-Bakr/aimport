// Turns the cells of a picture into flat parts with colours, a line or places (docs/builder.md).

import earcut from 'earcut';

/** A point in cells, to the right and down. */
export type Spot = [number, number];

/** The cells of a picture, each with red, green, blue and opacity from 0 to 255. */
export interface Raster {
  /** Cells in a row. */
  width: number;
  /** Count of rows. */
  height: number;
  /** The four numbers of all cells. */
  pixels: ArrayLike<number>;
}

/** The cells of a picture, sorted into a few colours. */
export interface Grid {
  /** Cells in a row. */
  width: number;
  /** Count of rows. */
  height: number;
  /** For each cell 0 if nothing is there, or the number of its colour, where the first one is 1. */
  cells: Uint8Array;
  /** The colours, as red, green and blue with two hexadecimal digits each. */
  colours: string[];
}

/** An area with its holes behind it. Neighbours share all points of the border between them. */
export type Area = Spot[][];

/** Everything with one colour. */
export interface Part {
  /** The colour. */
  colour: string;
  /** Its areas. */
  areas: Area[];
}

type Rgb = [number, number, number];

const OPAQUE = 128;
const SIDES = [
  [0, -1],
  [1, 0],
  [0, 1],
  [-1, 0],
] as const;
const SAME = 24;
const APART = 48;
const BACKGROUND = 40;
const LEAST_SHARE = 0.004;
const INNER_SHARE = 0.1;
const ROUNDS = 6;
const SPECK = 0.0002;
const STAIRS = 0.8;
const COARSEST = 11;
const FULL = 512;

/** Returns how different two colours are. */
const differ = (a: Rgb, b: Rgb): number => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);

/** Returns the numbers of the cells beside a cell. */
function* beside(cell: number, width: number, height: number): Generator<number> {
  const [x, y] = [cell % width, Math.floor(cell / width)];
  for (const [right, down] of SIDES) {
    const [i, j] = [x + right, y + down];
    if (i >= 0 && i < width && j >= 0 && j < height) yield j * width + i;
  }
}

/** Returns the item that is there most often. */
function commonest<T>(items: Iterable<T>): T | undefined {
  const counts = new Map<T, number>();
  for (const item of items) counts.set(item, (counts.get(item) ?? 0) + 1);
  let best: [T, number] | undefined;
  for (const entry of counts) if (!best || entry[1] > best[1]) best = entry;
  return best?.[0];
}

/** Reads the colour of a cell. */
const colourAt = ({ pixels }: Raster, cell: number): Rgb => [
  pixels[cell * 4],
  pixels[cell * 4 + 1],
  pixels[cell * 4 + 2],
];

/** Returns the numbers of all cells at the border of a picture. */
function rim({ width, height }: Raster): number[] {
  const all = Array.from({ length: width * height }, (_, cell) => cell);
  return all.filter((cell) => {
    const [x, y] = [cell % width, Math.floor(cell / width)];
    return x === 0 || y === 0 || x === width - 1 || y === height - 1;
  });
}

/** Tells for each cell whether something is there. */
function present(raster: Raster, dropsBackground: boolean): boolean[] {
  const { width, height, pixels } = raster;
  const is = Array.from({ length: width * height }, (_, cell) => pixels[cell * 4 + 3] >= OPAQUE);
  if (!dropsBackground || is.includes(false)) return is;
  const border = rim(raster);
  const key = commonest(border.map((cell) => colourAt(raster, cell).join()));
  const ground = (key ?? '').split(',').map(Number) as Rgb;
  const open = border.filter((cell) => differ(colourAt(raster, cell), ground) < BACKGROUND);
  for (const cell of open) is[cell] = false;
  for (let cell = open.pop(); cell !== undefined; cell = open.pop()) {
    for (const next of beside(cell, width, height)) {
      if (!is[next] || differ(colourAt(raster, next), ground) >= BACKGROUND) continue;
      is[next] = false;
      open.push(next);
    }
  }
  return is;
}

/** Tells whether a cell looks like all cells beside it, and so is no blend at an edge. */
function isInner(raster: Raster, is: boolean[], cell: number): boolean {
  const own = colourAt(raster, cell);
  for (const next of beside(cell, raster.width, raster.height)) {
    if (!is[next] || differ(colourAt(raster, next), own) > SAME) return false;
  }
  return true;
}

/** Returns the number of the nearest colour. */
function nearest(colour: Rgb, all: Rgb[]): number {
  let best = 0;
  for (let i = 1; i < all.length; i++) {
    if (differ(colour, all[i]) < differ(colour, all[best])) best = i;
  }
  return best;
}

/** A colour and how many cells have it. */
interface Bin {
  /** The colour. */
  colour: Rgb;
  /** Count of the cells. */
  count: number;
}

/** Counts how many cells have about the same colour. */
function bins(raster: Raster, cells: number[]): Bin[] {
  const all = new Map<number, [number, number, number, number]>();
  for (const cell of cells) {
    const [r, g, b] = colourAt(raster, cell);
    const key = ((r >> 3) << 10) | ((g >> 3) << 5) | (b >> 3);
    const sum = all.get(key) ?? [0, 0, 0, 0];
    all.set(key, [sum[0] + r, sum[1] + g, sum[2] + b, sum[3] + 1]);
  }
  const found = [...all.values()].map(([r, g, b, count]) => ({
    colour: [r / count, g / count, b / count] as Rgb,
    count,
  }));
  return found.toSorted((a, b) => b.count - a.count);
}

/** Moves each colour into the middle of the cells that are nearest to it. */
function centred(colours: Rgb[], all: Bin[]): Bin[] {
  const sums = colours.map(() => [0, 0, 0, 0]);
  for (const { colour, count } of all) {
    const sum = sums[nearest(colour, colours)];
    colour.forEach((value, i) => (sum[i] += value * count));
    sum[3] += count;
  }
  return sums.map(([r, g, b, count], i) => ({
    colour: count ? [r / count, g / count, b / count] : colours[i],
    count,
  }));
}

/** Chooses the colours that stand for all cells, at most so many. */
function palette(raster: Raster, is: boolean[], most: number): Rgb[] {
  const cells = is.flatMap((there, cell) => (there ? [cell] : []));
  const inner = cells.filter((cell) => isInner(raster, is, cell));
  const all = bins(raster, inner.length >= cells.length * INNER_SHARE ? inner : cells);
  const total = all.reduce((sum, { count }) => sum + count, 0);
  let found: Bin[] = [];
  for (const bin of all) {
    if (found.length === most) break;
    if (found.every(({ colour }) => differ(colour, bin.colour) > APART)) found.push(bin);
  }
  for (let round = 0; round < ROUNDS; round++) {
    found = centred(
      found.map(({ colour }) => colour),
      all,
    );
  }
  const large = found.filter(({ count }, i) => i === 0 || count >= total * LEAST_SHARE);
  return large.map(({ colour }) => colour);
}

/** Gives each cell the commonest colour of the nine around it, which takes away blends at edges. */
function calmed({ width, height, cells, colours }: Grid): Grid {
  const calm = cells.map((own, cell) => {
    const [x, y] = [cell % width, Math.floor(cell / width)];
    const counts = new Uint8Array(colours.length + 1);
    for (let j = Math.max(0, y - 1); j <= Math.min(height - 1, y + 1); j++) {
      for (let i = Math.max(0, x - 1); i <= Math.min(width - 1, x + 1); i++) {
        counts[cells[j * width + i]]++;
      }
    }
    const best = counts.indexOf(Math.max(...counts));
    return counts[best] > counts[own] + 1 ? best : own;
  });
  return { width, height, cells: calm, colours };
}

/** Finds the connected pieces of a grid. Returns the number of the piece of each cell, and the cells of each piece. */
function pieces({ width, height, cells }: Grid): [Int32Array, number[][]] {
  const numbers = new Int32Array(cells.length).fill(-1);
  const all: number[][] = [];
  for (let start = 0; start < cells.length; start++) {
    if (numbers[start] >= 0) continue;
    const piece = [start];
    numbers[start] = all.length;
    for (const cell of piece) {
      for (const next of beside(cell, width, height)) {
        if (numbers[next] >= 0 || cells[next] !== cells[start]) continue;
        numbers[next] = all.length;
        piece.push(next);
      }
    }
    all.push(piece);
  }
  return [numbers, all];
}

/** Lets tiny spots and holes join what is around them. */
function cleaned(grid: Grid): Grid {
  const { width, height } = grid;
  const cells = grid.cells.slice();
  const least = Math.max(4, SPECK * cells.length);
  const small = pieces(grid)[1].filter((piece) => piece.length < least);
  for (const piece of small.toSorted((a, b) => a.length - b.length)) {
    const own = cells[piece[0]];
    const around = piece.flatMap((cell) => [...beside(cell, width, height)].map((it) => cells[it]));
    const other = commonest(around.filter((it) => it !== own));
    if (other !== undefined) for (const cell of piece) cells[cell] = other;
  }
  return { ...grid, cells };
}

/** Writes a colour with hexadecimal digits. */
const written = (colour: Rgb): string =>
  colour.map((value) => Math.round(value).toString(16).padStart(2, '0')).join('');

/** Sorts the cells of a picture into at most so many colours. */
export function sortColours(raster: Raster, most: number, dropsBackground: boolean): Grid {
  const { width, height } = raster;
  const is = present(raster, dropsBackground);
  const colours = is.includes(true) && most > 0 ? palette(raster, is, most) : [];
  const cells = Uint8Array.from(is, (there, cell) =>
    there && colours.length ? nearest(colourAt(raster, cell), colours) + 1 : 0,
  );
  return cleaned(calmed({ width, height, cells, colours: colours.map(written) }));
}

/** Returns a grid that only knows where something is. */
export const flattened = (grid: Grid): Grid => ({
  ...grid,
  cells: grid.cells.map((cell) => Math.min(cell, 1)),
  colours: grid.colours.slice(0, 1),
});

/** Returns how far a line may be off, in cells, for a detail from 0 to 1. */
export const toleranceOf = (detail: number, { width, height }: Grid): number =>
  STAIRS + (COARSEST * (1 - detail) ** 2 * Math.max(width, height)) / FULL;

/** Returns the distance of a point from the line between two others. */
function off(point: Spot, from: Spot, to: Spot): number {
  const [dx, dy] = [to[0] - from[0], to[1] - from[1]];
  const long = dx * dx + dy * dy;
  const along = long ? ((point[0] - from[0]) * dx + (point[1] - from[1]) * dy) / long : 0;
  const share = Math.max(0, Math.min(1, along));
  return Math.hypot(point[0] - from[0] - dx * share, point[1] - from[1] - dy * share);
}

/** Leaves out the points of a line that are nearly on the way between others (Douglas–Peucker). */
export function thin(line: Spot[], tolerance: number): Spot[] {
  const keeps = new Set([0, line.length - 1]);
  const open: [number, number][] = [[0, line.length - 1]];
  for (let span = open.pop(); span; span = open.pop()) {
    const [first, last] = span;
    let [worst, far] = [0, tolerance];
    for (let i = first + 1; i < last; i++) {
      const distance = off(line[i], line[first], line[last]);
      if (distance > far) [worst, far] = [i, distance];
    }
    if (!worst) continue;
    keeps.add(worst);
    open.push([first, worst], [worst, last]);
  }
  return line.filter((_, i) => keeps.has(i));
}

/** Tells which of two points comes first in the rows of a picture. */
const order = (a: Spot, b: Spot): number => a[1] - b[1] || a[0] - b[0];

/** Thins a line the same way in both directions, so that both sides of a border keep the same points. */
function thinBoth(line: Spot[], tolerance: number): Spot[] {
  const [first, last] = [line[0], line.at(-1) ?? line[0]];
  const way = order(first, last) || order(line[1], line.at(-2) ?? line[1]);
  return way <= 0 ? thin(line, tolerance) : thin(line.toReversed(), tolerance).toReversed();
}

/** Follows the borders of the pieces of a grid. */
class Borders {
  /** The number of the piece of each cell. */
  private readonly numbers: Int32Array;

  /** Knows the grid, and how far lines may be off. */
  constructor(
    private readonly grid: Grid,
    private readonly tolerance: number,
  ) {
    [this.numbers] = pieces(grid);
  }

  /** Returns the areas of all pieces with something in them, each with the number of its colour. */
  areas(): [number, Area][] {
    const { width, height, cells } = this.grid;
    const seen = new Uint8Array(cells.length);
    const all = new Map<number, [number, Area]>();
    for (let cell = 0; cell < cells.length; cell++) {
      const isTop = this.piece(cell % width, Math.floor(cell / width) - 1) !== this.numbers[cell];
      if (!cells[cell] || !isTop || seen[cell]) continue;
      const ring = this.closed(this.ring(cell, seen));
      const entry = all.get(this.numbers[cell]) ?? [cells[cell], []];
      if (ring.length > 2) entry[1].push(ring);
      all.set(this.numbers[cell], entry);
    }
    if (!height) return [];
    const areas = [...all.values()].map(([colour, rings]): [number, Area] => [
      colour,
      rings.toSorted((a, b) => surface(b) - surface(a)),
    ]);
    return areas.filter(([, area]) => area.length > 0 && surface(area[0]) > 0);
  }

  /** Returns the number of the piece at a place, or a negative one outside. */
  private piece(x: number, y: number): number {
    const { width, height } = this.grid;
    return x < 0 || y < 0 || x >= width || y >= height ? -1 : this.numbers[y * width + x];
  }

  /** Follows a border from the top of a cell on, with its piece on the right. Marks the tops that it passes. */
  private ring(cell: number, seen: Uint8Array): Spot[] {
    const { width } = this.grid;
    const own = this.numbers[cell];
    const start: Spot = [cell % width, Math.floor(cell / width)];
    const ring: Spot[] = [];
    let [[x, y], dx, dy] = [start, 1, 0];
    do {
      if (dx === 1) seen[y * width + x] = 1;
      ring.push([x, y]);
      [x, y] = [x + dx, y + dy];
      const right = this.piece(x + (dx - dy - 1) / 2, y + (dy + dx - 1) / 2) === own;
      const left = this.piece(x + (dx + dy - 1) / 2, y + (dy - dx - 1) / 2) === own;
      if (!right) [dx, dy] = [-dy, dx];
      else if (left) [dx, dy] = [dy, -dx];
    } while (x !== start[0] || y !== start[1] || dx !== 1);
    return ring;
  }

  /** Tells whether more than two borders meet at a point. */
  private isKnot([x, y]: Spot): boolean {
    const around = [
      this.piece(x - 1, y - 1),
      this.piece(x, y - 1),
      this.piece(x, y),
      this.piece(x - 1, y),
    ];
    return around.filter((piece, i) => piece !== around[(i + 1) % 4]).length > 2;
  }

  /** Thins a ring from one knot to the next one. One without knots begins at its first point in the picture. */
  private closed(ring: Spot[]): Spot[] {
    const knots = ring.flatMap((spot, i) => (this.isKnot(spot) ? [i] : []));
    if (!knots.length) {
      const first = ring.reduce((best, spot, i) => (order(spot, ring[best]) < 0 ? i : best), 0);
      knots.push(first);
    }
    const round = [...ring.slice(knots[0]), ...ring.slice(0, knots[0]), ring[knots[0]]];
    const stops = [...knots.map((knot) => knot - knots[0]), ring.length];
    const lines = stops.slice(1).map((stop, i) => round.slice(stops[i], stop + 1));
    return lines.flatMap((line) => thinBoth(line, this.tolerance).slice(0, -1));
  }
}

/** Returns twice the surface of a ring, which is negative if it is a hole. */
export function surface(ring: Spot[]): number {
  return ring.reduce((sum, [x, y], i) => {
    const [u, v] = ring[(i + 1) % ring.length];
    return sum + x * v - u * y;
  }, 0);
}

/** Returns the areas of each colour. */
export function partsOf(grid: Grid, detail: number): Part[] {
  const areas = new Borders(grid, toleranceOf(detail, grid)).areas();
  const parts = grid.colours.map((colour, i) => ({
    colour,
    areas: areas.filter(([number]) => number === i + 1).map(([, area]) => area),
  }));
  return parts.filter((part) => part.areas.length > 0);
}

/** Cuts an area into triangles. Returns all points, and three numbers of them for each triangle, clockwise. */
export function cut(area: Area): [Spot[], [number, number, number][]] {
  const spots = area.flat();
  const holes = area
    .slice(0, -1)
    .map((_, i) => area.slice(0, i + 1).reduce((sum, ring) => sum + ring.length, 0));
  const flat = earcut(spots.flat(), holes);
  const triangles = Array.from({ length: flat.length / 3 }, (_, i): [number, number, number] => {
    const [a, b, c] = flat.slice(i * 3, i * 3 + 3);
    const isClockwise = surface([spots[a], spots[b], spots[c]]) > 0;
    return isClockwise ? [a, b, c] : [a, c, b];
  });
  return [spots, triangles];
}

/** Returns the longest line around something. */
export function outline(grid: Grid, detail: number): Spot[] {
  const areas = partsOf(flattened(grid), detail).flatMap((part) => part.areas);
  const round = (ring: Spot[]): number =>
    ring.reduce((sum, [x, y], i) => {
      const [u, v] = ring[(i + 1) % ring.length];
      return sum + Math.hypot(u - x, v - y);
    }, 0);
  const rings = areas.map(([ring]) => ring).toSorted((a, b) => round(b) - round(a));
  return rings[0] ?? [];
}

/** Returns the number of the point of a ring that is nearest to a place, and how far away that is. */
function nearestTo(ring: Spot[], [x, y]: Spot): [number, number] {
  const far = ring.map(([u, v]) => Math.hypot(u - x, v - y));
  const best = Math.min(...far);
  return [far.indexOf(best), best];
}

/** Returns a way around all separate parts: around one, then on to the nearest one that is left. */
export function tour(grid: Grid, detail: number): Spot[] {
  const areas = partsOf(flattened(grid), detail).flatMap((part) => part.areas);
  const left = areas.map(([ring]) => ring).toSorted((a, b) => boxOf(a)[0][0] - boxOf(b)[0][0]);
  if (left.length < 2) return left[0] ?? [];
  const way: Spot[] = [];
  let place: Spot = [0, 0];
  for (let next = left.shift(); next; next = left.shift()) {
    const [start] = nearestTo(next, place);
    way.push(...next.slice(start), ...next.slice(0, start + 1));
    place = next[start];
    const from = place;
    left.sort((a, b) => nearestTo(a, from)[1] - nearestTo(b, from)[1]);
  }
  return way;
}

/** Returns places all over a shape that are so many cells apart, in rows that are shifted by half. */
export function spread({ width, height, cells }: Grid, gap: number): Spot[] {
  const [low, high] = boundsOf({ width, height, cells, colours: [] });
  const row = (gap * Math.sqrt(3)) / 2;
  const rows = Math.floor((high[1] - low[1]) / row);
  const top = (low[1] + high[1] - rows * row) / 2;
  const middle = (low[0] + high[0]) / 2;
  const all = Array.from({ length: Math.max(0, rows + 1) }).map((_row, j) => {
    const shift = j % 2 ? gap / 2 : 0;
    const count = Math.ceil((high[0] - low[0]) / gap / 2) + 1;
    return Array.from({ length: 2 * count + 1 }, (_, i): Spot => [
      middle + shift + (i - count) * gap,
      top + j * row,
    ]);
  });
  const isThere = ([x, y]: Spot): boolean => {
    const [i, j] = [Math.floor(x), Math.min(height - 1, Math.floor(y))];
    return i >= 0 && i < width && j >= 0 && cells[j * width + i] > 0;
  };
  return all.flat().filter(isThere);
}

/** Returns the corners of the box around some points. */
export const boxOf = (spots: Spot[]): [Spot, Spot] =>
  spots.length
    ? [
        [Math.min(...spots.map(([x]) => x)), Math.min(...spots.map(([, y]) => y))],
        [Math.max(...spots.map(([x]) => x)), Math.max(...spots.map(([, y]) => y))],
      ]
    : [
        [0, 0],
        [0, 0],
      ];

/** Returns the corners of the box around everything. */
export function boundsOf({ width, cells }: Grid): [Spot, Spot] {
  const low: Spot = [Infinity, Infinity];
  const high: Spot = [0, 0];
  cells.forEach((there, cell) => {
    if (!there) return;
    const spot: Spot = [cell % width, Math.floor(cell / width)];
    for (const axis of [0, 1]) {
      low[axis] = Math.min(low[axis], spot[axis]);
      high[axis] = Math.max(high[axis], spot[axis] + 1);
    }
  });
  return low[0] === Infinity
    ? [
        [0, 0],
        [0, 0],
      ]
    : [low, high];
}
