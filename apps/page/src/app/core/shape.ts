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

const TONES = 16;
const MANY_TONES = 40;
const RARE = 1 / 2000;
const SOLID = 0.98;

/** Tells whether a picture has soft colours and no holes, as photos do. */
export function isSoft({ pixels }: Raster): boolean {
  const counts = new Map<number, number>();
  let solid = 0;
  for (let at = 0; at < pixels.length; at += 4) {
    if (pixels[at + 3] < 255) continue;
    solid++;
    const [r, g, b] = [0, 1, 2].map((c) => Math.floor(pixels[at + c] / TONES));
    const tone = (r * TONES + g) * TONES + b;
    counts.set(tone, (counts.get(tone) ?? 0) + 1);
  }
  const usual = [...counts.values()].filter((count) => count > solid * RARE);
  return solid > (pixels.length / 4) * SOLID && usual.length > MANY_TONES;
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
  /** For each area how many layers are behind it. */
  levels: number[];
}

type Rgb = [number, number, number];

const OPAQUE = 128;
const SIDES = [0, 1, 2, 3];
const SAME = 24 ** 2;
const APART = 24;
const BACKGROUND = 40;
const MOST = 0.5;
const LEAST_GAIN = 1;
const ROUNDS = 6;
const ALIKE = 20;
const NOTHING = 60;
const NO_BOX: [Spot, Spot] = [
  [0, 0],
  [0, 0],
];

/** Returns how different two colours are. */
const differ = (a: Rgb, b: Rgb): number => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);

/** Returns the number of the cell on one of the four sides of another one, or a negative one outside. */
function beside(cell: number, side: number, width: number, count: number): number {
  if (side === 0) return cell - width;
  if (side === 1) return (cell + 1) % width ? cell + 1 : -1;
  if (side === 2) return cell + width < count ? cell + width : -1;
  return cell % width ? cell - 1 : -1;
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
const present = ({ width, height, pixels }: Raster): boolean[] =>
  Array.from({ length: width * height }, (_, cell) => pixels[cell * 4 + 3] >= OPAQUE);

/** Tells whether something is in every cell of a picture. */
export const isFull = (raster: Raster): boolean => !present(raster).includes(false);

/** Returns the colour of the background, if a picture has one that is not transparent. */
function groundOf(raster: Raster): Rgb | null {
  if (!isFull(raster)) return null;
  const border = rim(raster);
  const key = commonest(border.map((cell) => colourAt(raster, cell).join()));
  const ground = (key ?? '').split(',').map(Number) as Rgb;
  const open = border.filter((cell) => differ(colourAt(raster, cell), ground) < BACKGROUND);
  return open.length < border.length * MOST ? null : ground;
}

/** Makes the background transparent that begins at some cells of the border. */
function cleared(raster: Raster, ground: Rgb, isOpen: (cell: number) => boolean): Raster {
  const { width, height } = raster;
  const pixels = new Uint8ClampedArray(raster.pixels);
  const is = present(raster);
  const isGround = (cell: number): boolean => differ(colourAt(raster, cell), ground) < BACKGROUND;
  const open = rim(raster).filter((cell) => is[cell] && isGround(cell) && isOpen(cell));
  for (const cell of open) is[cell] = false;
  for (let cell = open.pop(); cell !== undefined; cell = open.pop()) {
    for (const side of SIDES) {
      const next = beside(cell, side, width, is.length);
      if (!is[next] || !isGround(next)) continue;
      is[next] = false;
      open.push(next);
    }
  }
  is.forEach((there, cell) => {
    if (!there) pixels[cell * 4 + 3] = 0;
  });
  return { width, height, pixels };
}

/** Returns a picture whose background is transparent. */
export function cutOut(raster: Raster): Raster {
  const ground = groundOf(raster);
  return ground ? cleared(raster, ground, () => true) : raster;
}

/** A picture of which only a part is used. */
export interface Cutting {
  /** The whole picture. */
  whole: Raster;
  /** The same without its background. */
  bare: Raster;
  /** The corners of the part, in cells of the whole picture. */
  corners: [Spot, Spot];
}

/** Makes the background of a part transparent. Its own border does not say what that is, but the whole picture does. */
export function cutOutPart(part: Raster, { whole, bare, corners: [low, high] }: Cutting): Raster {
  const ground = groundOf(whole);
  if (!ground) return part;
  const { width, pixels } = bare;
  const by = [(high[0] - low[0]) / part.width, (high[1] - low[1]) / part.height];
  return cleared(part, ground, (cell) => {
    const x = Math.floor(low[0] + ((cell % part.width) + 0.5) * by[0]);
    const y = Math.floor(low[1] + (Math.floor(cell / part.width) + 0.5) * by[1]);
    return pixels[(y * width + x) * 4 + 3] < OPAQUE;
  });
}

/** Returns the square of how different the colours of two cells are. */
const differAt = ({ pixels }: Raster, a: number, b: number): number =>
  (pixels[a * 4] - pixels[b * 4]) ** 2 +
  (pixels[a * 4 + 1] - pixels[b * 4 + 1]) ** 2 +
  (pixels[a * 4 + 2] - pixels[b * 4 + 2]) ** 2;

/** Tells whether a cell looks like all cells beside it, and so is no blend at an edge. */
function isInner(raster: Raster, is: boolean[], cell: number): boolean {
  for (const side of SIDES) {
    const next = beside(cell, side, raster.width, is.length);
    if (next >= 0 && (!is[next] || differAt(raster, cell, next) > SAME)) return false;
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
  /** Count of the cells that look like all cells beside them. */
  inner: number;
  /** Count of the cells at an edge. */
  outer: number;
}

/** Counts how many cells have about the same colour. */
function bins(raster: Raster, is: boolean[]): Bin[] {
  const all = new Map<number, [number, number, number, number, number]>();
  for (let cell = 0; cell < is.length; cell++) {
    if (!is[cell]) continue;
    const [r, g, b] = colourAt(raster, cell);
    const key = ((r >> 3) << 10) | ((g >> 3) << 5) | (b >> 3);
    let sum = all.get(key);
    if (!sum) all.set(key, (sum = [0, 0, 0, 0, 0]));
    sum[0] += r;
    sum[1] += g;
    sum[2] += b;
    sum[isInner(raster, is, cell) ? 3 : 4]++;
  }
  return [...all.values()].map(([r, g, b, inner, outer]) => {
    const count = inner + outer;
    return { colour: [r / count, g / count, b / count], inner, outer };
  });
}

/** Returns how different a colour is from all blends of two others. */
function apart(colour: Rgb, from: Rgb, to: Rgb): number {
  const way = to.map((value, i) => value - from[i]);
  const long = way.reduce((sum, value) => sum + value * value, 0);
  const along = way.reduce((sum, value, i) => sum + value * (colour[i] - from[i]), 0);
  const share = long ? Math.max(0, Math.min(1, along / long)) : 0;
  return differ(colour, from.map((value, i) => value + way[i] * share) as Rgb);
}

/** Tells how much closer a picture gets with the colour of a bin. At an edge, a blend of two others gains nothing. */
class Gain {
  /** The colours so far. */
  readonly found: Rgb[] = [];
  /** For each bin how different its colour is from the nearest one. */
  private readonly far: number[];
  /** For each bin how different its colour is from the nearest blend of two. */
  private readonly mixed: number[];

  /** Knows the colours of the picture, and begins with the one that most cells have. */
  constructor(private readonly all: Bin[]) {
    this.far = all.map(() => Infinity);
    this.mixed = all.map(() => Infinity);
    const weight = ({ inner, outer }: Bin): number => inner * (all.length + 1) + outer;
    this.add(all.reduce((best, bin) => (weight(bin) > weight(best) ? bin : best)).colour);
  }

  /** Adds a colour. */
  private add(colour: Rgb): void {
    this.all.forEach((bin, i) => {
      this.far[i] = Math.min(this.far[i], differ(bin.colour, colour));
      const blends = this.found.map((other) => apart(bin.colour, other, colour));
      this.mixed[i] = Math.min(this.mixed[i], this.far[i], ...blends);
    });
    this.found.push(colour);
  }

  /** Adds the colour that brings the picture closest, unless that is hardly any closer. */
  next(cells: number): boolean {
    let [best, most] = [-1, LEAST_GAIN * cells];
    this.all.forEach(({ inner, outer }, i) => {
      const gain = inner * this.far[i] ** 2 + outer * this.mixed[i] ** 2;
      if (this.far[i] > APART && gain > most) [best, most] = [i, gain];
    });
    if (best >= 0) this.add(this.all[best].colour);
    return best >= 0;
  }
}

/** Moves each colour into the middle of the cells that are nearest to it. One that is only at edges stays. */
function centred(colours: Rgb[], all: Bin[]): Rgb[] {
  const sums = colours.map(() => [0, 0, 0, 0]);
  for (const { colour, inner } of all) {
    if (!inner) continue;
    const sum = sums[nearest(colour, colours)];
    colour.forEach((value, i) => (sum[i] += value * inner));
    sum[3] += inner;
  }
  return sums.map(([r, g, b, count], i) =>
    count ? [r / count, g / count, b / count] : colours[i],
  );
}

/** Chooses the colours that stand for all cells, at most so many. */
function palette(raster: Raster, is: boolean[], most: number): Rgb[] {
  const all = bins(raster, is);
  const cells = all.reduce((sum, { inner, outer }) => sum + inner + outer, 0);
  const gain = new Gain(all);
  while (gain.found.length < most && gain.next(cells));
  let found = gain.found;
  for (let round = 0; round < ROUNDS; round++) found = centred(found, all);
  return found;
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

/** The connected pieces of a grid. */
export interface Pieces {
  /** The number of the piece of each cell. */
  numbers: Int32Array;
  /** The first cell of each piece. */
  firsts: number[];
  /** Count of the cells of each piece. */
  sizes: number[];
}

/** Finds the connected pieces of a grid. */
export function piecesOf({ width, cells }: Grid): Pieces {
  const numbers = new Int32Array(cells.length).fill(-1);
  const open = new Int32Array(cells.length);
  const [firsts, sizes]: number[][] = [[], []];
  for (let start = 0; start < cells.length; start++) {
    if (numbers[start] >= 0) continue;
    const own = firsts.length;
    let count = 0;
    open[count++] = start;
    numbers[start] = own;
    for (let i = 0; i < count; i++) {
      for (const side of SIDES) {
        const next = beside(open[i], side, width, cells.length);
        if (next < 0 || numbers[next] >= 0 || cells[next] !== cells[start]) continue;
        numbers[next] = own;
        open[count++] = next;
      }
    }
    firsts.push(start);
    sizes.push(count);
  }
  return { numbers, firsts, sizes };
}

/** The pieces of a grid while small ones join others. */
class Joining {
  /** The number of the piece of each cell. */
  private readonly numbers: Int32Array;
  /** The colour of each piece. */
  private readonly own: number[];
  /** Count of the cells of each piece, with all that have joined it. */
  private readonly sizes: number[];
  /** What each piece has joined, or itself. */
  private readonly homes: number[];
  /** How long the border between each piece and each of its neighbours is. */
  private readonly near: Map<number, number>[];
  /** The colours as numbers. */
  private readonly paints: Rgb[];

  /** Finds the pieces and their neighbours. */
  constructor(private readonly grid: Grid) {
    const { numbers, firsts, sizes } = piecesOf(grid);
    this.numbers = numbers;
    this.own = firsts.map((cell) => grid.cells[cell]);
    this.sizes = sizes;
    this.homes = firsts.map((_, i) => i);
    this.near = firsts.map(() => new Map<number, number>());
    this.paints = grid.colours.map((colour) => read(colour));
    for (let cell = 0; cell < numbers.length; cell++) {
      if ((cell + 1) % grid.width) this.meet(cell, cell + 1);
      if (cell + grid.width < numbers.length) this.meet(cell, cell + grid.width);
    }
  }

  /** Notes that two cells are beside each other. */
  private meet(cell: number, next: number): void {
    const [a, b] = [this.numbers[cell], this.numbers[next]];
    if (a === b) return;
    this.near[a].set(b, (this.near[a].get(b) ?? 0) + 1);
    this.near[b].set(a, (this.near[b].get(a) ?? 0) + 1);
  }

  /** Returns the piece that another one is part of now. */
  private home(piece: number): number {
    let at = piece;
    while (this.homes[at] !== at) at = this.homes[at] = this.homes[this.homes[at]];
    return at;
  }

  /** Tells how much a piece would like to join another one: along a long border, and if both look alike. */
  private pull(piece: number, other: number, border: number): number {
    const [a, b] = [this.paints[this.own[piece] - 1], this.paints[this.own[other] - 1]];
    return border / (ALIKE + (a && b ? differ(a, b) : NOTHING));
  }

  /** Lets a piece join the neighbour that suits it best. */
  private join(piece: number): void {
    const near = new Map<number, number>();
    for (const [other, border] of this.near[piece]) {
      const home = this.home(other);
      if (home !== piece) near.set(home, (near.get(home) ?? 0) + border);
    }
    let [best, most] = [-1, 0];
    for (const [other, border] of near) {
      const pull = this.pull(piece, other, border);
      if (pull > most) [best, most] = [other, pull];
    }
    if (best < 0) return;
    this.homes[piece] = best;
    this.sizes[best] += this.sizes[piece];
    const into = this.near[best];
    for (const [other, border] of near) {
      if (other !== best) into.set(other, (into.get(other) ?? 0) + border);
    }
  }

  /** Lets all pieces with fewer cells join others, the smallest ones first. Returns the grid that is left. */
  without(least: number): Grid {
    const isSmall = (piece: number): boolean =>
      this.homes[piece] === piece && this.sizes[piece] < least;
    let small = this.homes.filter(isSmall);
    for (let before = Infinity; small.length && small.length < before;) {
      for (const piece of small.toSorted((a, b) => this.sizes[a] - this.sizes[b])) {
        if (isSmall(piece)) this.join(piece);
      }
      before = small.length;
      small = small.filter(isSmall);
    }
    const cells = this.grid.cells.map((_, cell) => this.own[this.home(this.numbers[cell])]);
    return { ...this.grid, cells };
  }
}

/** Lets spots and holes with fewer cells join what is around them. */
export const cleaned = (grid: Grid, least: number): Grid => new Joining(grid).without(least);

/** Reads a colour with hexadecimal digits. */
const read = (colour: string): Rgb => {
  const all = parseInt(colour, 16);
  return [all >> 16, (all >> 8) & 255, all & 255];
};

/** Writes a colour with hexadecimal digits. */
const written = (colour: Rgb): string =>
  colour.map((value) => Math.round(value).toString(16).padStart(2, '0')).join('');

/** Sorts the cells of a picture into at most so many colours. */
export function sortColours(raster: Raster, most: number, dropsBackground: boolean): Grid {
  const { width, height } = raster;
  const is = present(dropsBackground ? cutOut(raster) : raster);
  const colours = is.includes(true) && most > 0 ? palette(raster, is, most) : [];
  const cells = Uint8Array.from(is, (there, cell) =>
    there && colours.length ? nearest(colourAt(raster, cell), colours) + 1 : 0,
  );
  return calmed({ width, height, cells, colours: colours.map(written) });
}

/** Returns where something is in a picture. */
export function silhouette(raster: Raster): Grid {
  const { width, height } = raster;
  return calmed({ width, height, cells: Uint8Array.from(present(raster), Number), colours: [''] });
}

/** Returns a grid that only knows where something is. */
export const flattened = (grid: Grid): Grid => ({
  ...grid,
  cells: grid.cells.map((cell) => Math.min(cell, 1)),
  colours: grid.colours.slice(0, 1),
});

/** Returns a picture that is transparent where nothing is in the grid of a coarser or finer one. */
export function without({ width, height, pixels }: Raster, grid: Grid): Raster {
  const left = new Uint8ClampedArray(pixels);
  for (let cell = 0; cell < width * height; cell++) {
    const x = Math.floor(((cell % width) * grid.width) / width);
    const y = Math.floor((Math.floor(cell / width) * grid.height) / height);
    if (!grid.cells[y * grid.width + x]) left[cell * 4 + 3] = 0;
  }
  return { width, height, pixels: left };
}

/** Returns twice the surface of a ring, which is negative if it is a hole. */
export function surface(ring: Spot[]): number {
  return ring.reduce((sum, [x, y], i) => {
    const [u, v] = ring[(i + 1) % ring.length];
    return sum + x * v - u * y;
  }, 0);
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
export function boxOf(spots: Spot[]): [Spot, Spot] {
  const [low, high]: [Spot, Spot] = [
    [Infinity, Infinity],
    [-Infinity, -Infinity],
  ];
  for (const spot of spots) {
    for (const axis of [0, 1]) {
      low[axis] = Math.min(low[axis], spot[axis]);
      high[axis] = Math.max(high[axis], spot[axis]);
    }
  }
  return spots.length ? [low, high] : NO_BOX;
}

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
  return low[0] === Infinity ? NO_BOX : [low, high];
}
