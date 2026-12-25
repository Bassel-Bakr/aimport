// Traces the colours of a picture with at most so many points (docs/builder.md).

import { type Grid, type Part, type Pieces, type Spot, cleaned, piecesOf, surface } from './shape';

/** The border between two pieces from one knot to the next one. The own piece is on the right. */
interface Stretch {
  /** The number of the own piece. */
  own: number;
  /** The number of the other piece, or a negative one if nothing is there. */
  other: number;
  /** All points, with both knots. */
  spots: Spot[];
  /** For each point how far a line has to be off at least to go without it. */
  ranks: number[];
}

/** The pieces of a grid and all borders between them. */
interface Borders {
  /** The number of the colour of each piece, or 0 if nothing is there. */
  colours: number[];
  /** Count of the cells of each piece. */
  sizes: number[];
  /** The borders of each piece. */
  stretches: Stretch[][];
}

/** A piece, and what lies in front of it. */
interface Layer {
  /** The number of the piece. */
  own: number;
  /** The piece itself, and all others behind which it goes on. */
  covered: Set<number>;
  /** How many layers are behind it. */
  level: number;
}

/** The least distance that lines may be off, which takes away the steps of the cells. */
export const FINEST = 0.8;

const COARSEST = 11;
const FULL = 512;
const TRIES = 12;
const SPOT = 8;
const LEAST = 4;

/** Returns how far a line was allowed to be off for a detail in percent, before there were numbers of vertices. */
export const toleranceOf = (detail: number, { width, height }: Grid): number =>
  ((FINEST + COARSEST * (1 - detail / 100) ** 2) * Math.max(width, height)) / FULL;

/** Tells which of two points comes first in the rows of a picture. */
const order = (a: Spot, b: Spot): number => a[1] - b[1] || a[0] - b[0];

/** Returns the distance of a point from the line between two others. */
function off(point: Spot, from: Spot, to: Spot): number {
  const [dx, dy] = [to[0] - from[0], to[1] - from[1]];
  const long = dx * dx + dy * dy;
  const along = long ? ((point[0] - from[0]) * dx + (point[1] - from[1]) * dy) / long : 0;
  const share = Math.max(0, Math.min(1, along));
  return Math.hypot(point[0] - from[0] - dx * share, point[1] - from[1] - dy * share);
}

/** Returns for each point of a line how far it has to be off at least to go without it (Douglas–Peucker). */
function ranksOf(line: Spot[]): number[] {
  const ranks = line.map(() => 0);
  ranks[0] = ranks[line.length - 1] = Infinity;
  const open: [number, number, number][] = [[0, line.length - 1, Infinity]];
  for (let span = open.pop(); span; span = open.pop()) {
    const [first, last, most] = span;
    let [worst, far] = [0, 0];
    for (let i = first + 1; i < last; i++) {
      const distance = off(line[i], line[first], line[last]);
      if (distance > far) [worst, far] = [i, distance];
    }
    if (!worst) continue;
    const own = Math.min(most, far);
    ranks[worst] = own;
    open.push([first, worst, own], [worst, last, own]);
  }
  return ranks;
}

/** Ranks the points of a border the same way in both directions, so that both sides of it keep the same points. */
function ranksOfBoth(line: Spot[]): number[] {
  const last = line.length - 1;
  const way = order(line[0], line[last]) || order(line[1], line[last - 1]);
  return way <= 0 ? ranksOf(line) : ranksOf(line.toReversed()).toReversed();
}

/** Follows the borders of the pieces of a grid. */
class Walk {
  /** Its pieces. */
  private readonly all: Pieces;

  /** Knows the grid. */
  constructor(private readonly grid: Grid) {
    this.all = piecesOf(grid);
  }

  /** Returns all borders. */
  borders(): Borders {
    const { width, cells } = this.grid;
    const seen = new Uint8Array(cells.length);
    const { numbers, firsts, sizes } = this.all;
    const stretches = firsts.map((): Stretch[] => []);
    for (let cell = 0; cell < cells.length; cell++) {
      const own = numbers[cell];
      const isTop = cell < width || numbers[cell - width] !== own;
      if (cells[cell] && isTop && !seen[cell]) stretches[own].push(...this.split(own, cell, seen));
    }
    return { colours: firsts.map((cell) => cells[cell]), sizes, stretches };
  }

  /** Returns the number of the piece at a place, or a negative one outside. */
  private piece(x: number, y: number): number {
    const { width, height } = this.grid;
    return x < 0 || y < 0 || x >= width || y >= height ? -1 : this.all.numbers[y * width + x];
  }

  /** Follows a border from the top of a cell on, with its piece on the right. Marks the tops that it passes. */
  private ring(cell: number, seen: Uint8Array): Spot[] {
    const { width } = this.grid;
    const own = this.all.numbers[cell];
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

  /** Splits a border at its knots. One without knots begins at its first point in the picture. */
  private split(own: number, cell: number, seen: Uint8Array): Stretch[] {
    const ring = this.ring(cell, seen);
    const knots = ring.flatMap((spot, i) => (this.isKnot(spot) ? [i] : []));
    if (!knots.length) {
      knots.push(ring.reduce((best, spot, i) => (order(spot, ring[best]) < 0 ? i : best), 0));
    }
    const round = [...ring.slice(knots[0]), ...ring.slice(0, knots[0]), ring[knots[0]]];
    const stops = [...knots.map((knot) => knot - knots[0]), ring.length];
    return stops.slice(1).map((stop, i) => {
      const spots = round.slice(stops[i], stop + 1);
      return { own, other: this.beyond(spots), spots, ranks: ranksOfBoth(spots) };
    });
  }

  /** Returns the number of the piece on the left of a border, or a negative one if nothing is there. */
  private beyond([[x, y], [u, v]]: Spot[]): number {
    const [dx, dy] = [u - x, v - y];
    const [i, j] = [x + (dx + dy - 1) / 2, y + (dy - dx - 1) / 2];
    const other = this.piece(i, j);
    return other >= 0 && this.grid.cells[j * this.grid.width + i] ? other : -1;
  }
}

/** Counts the points that a border keeps, without its last one. */
function weightOf({ ranks }: Stretch, tolerance: number): number {
  let count = 0;
  for (const rank of ranks) if (rank > tolerance) count++;
  return count - 1;
}

/** Returns the points that a border keeps, without the last one. */
const kept = ({ spots, ranks }: Stretch, tolerance: number): Spot[] =>
  spots.filter((_, i) => i < spots.length - 1 && ranks[i] > tolerance);

/** Tells how far to the right a border goes on after another one, from 0 for the right to 3 for back. */
function turn({ spots: before }: Stretch, { spots: after }: Stretch): number {
  const [[a, b], [c, d]] = before.slice(-2);
  const [[x, y], [u, v]] = after;
  const [dx, dy, i, j] = [c - a, d - b, u - x, v - y];
  if (i === dx && j === dy) return 1;
  if (i === -dy && j === dx) return 0;
  return i === dy && j === -dx ? 2 : 3;
}

/** Puts borders together to closed lines. */
function ringsOf(stretches: Stretch[]): Stretch[][] {
  const starts = Map.groupBy(stretches, ({ spots }) => spots[0].join());
  const left = new Set(stretches);
  const rings: Stretch[][] = [];
  for (const first of stretches) {
    const ring: Stretch[] = [];
    for (let at: Stretch | undefined = first; at && left.delete(at);) {
      const own: Stretch = at;
      ring.push(own);
      const next = (starts.get((own.spots.at(-1) ?? []).join()) ?? []).filter((it) => left.has(it));
      at = next.toSorted((a, b) => turn(own, a) - turn(own, b)).at(0);
    }
    if (ring.length) rings.push(ring);
  }
  return rings;
}

/** Finds the least distance that lines may be off for which something has at most so many points. */
function finest(most: number, longest: number, count: (tolerance: number) => number): number {
  let [low, high] = [FINEST, Math.max(longest, 1)];
  if (count(low) <= most) return low;
  for (let i = 0; i < TRIES; i++) {
    const middle = Math.sqrt(low * high);
    if (count(middle) > most) low = middle;
    else high = middle;
  }
  return high;
}

/** Knows the borders of a grid for every distance that lines may be off. */
export class Tracing {
  /** The borders without spots that are too small, for each size of these. */
  private readonly known = new Map<number, Borders>();

  /** Knows the grid, and whether the shape has a thickness, so that nothing can lie in front of it. */
  constructor(
    private readonly grid: Grid,
    private readonly isThick: boolean,
  ) {}

  /** Returns the least distance that lines may be off for a mesh with at most so many vertices. */
  within(most: number): number {
    return finest(most, Math.max(this.grid.width, this.grid.height), (it) => this.count(it));
  }

  /** Counts the vertices of the mesh if lines may be so far off. */
  count(tolerance: number): number {
    const borders = this.borders(tolerance);
    const weigh = (all: Stretch[]): number =>
      all.reduce((sum, stretch) => sum + weightOf(stretch, tolerance), 0);
    const layers = this.layers(borders, tolerance);
    const front = layers.reduce((sum, layer) => sum + weigh(edgesOf(borders, layer)), 0);
    const outer = borders.stretches.flat().filter(({ other }) => other < 0);
    return this.isThick ? 2 * front + 4 * weigh(outer) : front;
  }

  /** Returns the areas of each colour if lines may be so far off. */
  parts(tolerance: number): Part[] {
    const borders = this.borders(tolerance);
    const parts = this.grid.colours.map((colour): Part => ({ colour, areas: [], levels: [] }));
    for (const layer of this.layers(borders, tolerance)) {
      const rings = ringsOf(edgesOf(borders, layer))
        .map((ring) => ring.flatMap((stretch) => kept(stretch, tolerance)))
        .filter((ring) => ring.length > 2)
        .toSorted((a, b) => surface(b) - surface(a));
      if (!rings.length || surface(rings[0]) <= 0) continue;
      const part = parts[borders.colours[layer.own] - 1];
      part.areas.push(rings);
      part.levels.push(layer.level);
    }
    return parts.filter((part) => part.areas.length > 0);
  }

  /** Returns the borders without spots that are too small for such a distance. */
  private borders(tolerance: number): Borders {
    const step = Math.max(0, Math.floor(Math.log2((SPOT * tolerance ** 2) / LEAST)));
    const known = this.known.get(step);
    if (known) return known;
    const borders = new Walk(cleaned(this.grid, LEAST * 2 ** step)).borders();
    this.known.set(step, borders);
    return borders;
  }

  /** Puts the pieces behind each other, the large ones at the back. */
  private layers({ colours, sizes, stretches }: Borders, tolerance: number): Layer[] {
    const all = colours.flatMap((colour, own) => (colour ? [own] : []));
    const layers = all
      .toSorted((a, b) => sizes[b] - sizes[a])
      .map((own): Layer => ({ own, covered: new Set([own]), level: 0 }));
    if (this.isThick) return layers;
    const near = stretches.map((own) => {
      const weights = new Map<number, number>();
      for (const it of own) {
        weights.set(it.other, (weights.get(it.other) ?? 0) + weightOf(it, tolerance));
      }
      return weights;
    });
    const places = new Map(layers.map(({ own }, i) => [own, i]));
    for (const [place, { own, covered, level }] of layers.entries()) {
      for (const at of covered) {
        for (const other of near[at].keys()) {
          const front = places.get(other) ?? -1;
          if (front <= place || covered.has(other) || !isWorthIt(near[other], covered)) continue;
          covered.add(other);
          layers[front].level = Math.max(layers[front].level, level + 1);
        }
      }
      covered.add(own);
    }
    return layers;
  }
}

/** Tells whether a border gets no longer if it goes around a neighbour too, whose borders have these weights. */
function isWorthIt(near: Map<number, number>, covered: Set<number>): boolean {
  let gain = 0;
  for (const [other, weight] of near) gain += covered.has(other) ? weight : -weight;
  return gain >= 0;
}

/** Returns the borders around a layer. */
const edgesOf = ({ stretches }: Borders, { covered }: Layer): Stretch[] =>
  [...covered].flatMap((own) => stretches[own].filter(({ other }) => !covered.has(other)));

/** Returns how long a closed line is. */
const lengthOf = (ring: Spot[]): number =>
  ring.reduce((sum, [x, y], i) => {
    const [u, v] = ring[(i + 1) % ring.length];
    return sum + Math.hypot(u - x, v - y);
  }, 0);

/** Returns the line around each separate part. */
const outlines = (tracing: Tracing, tolerance: number): Spot[][] =>
  tracing.parts(tolerance).flatMap((part) => part.areas.map(([ring]) => ring));

/** Returns the longest line around something. */
export const outline = (tracing: Tracing, tolerance: number): Spot[] =>
  outlines(tracing, tolerance).toSorted((a, b) => lengthOf(b) - lengthOf(a))[0] ?? [];

/** Returns the number of the point of a ring that is nearest to a place, and how far away that is. */
function nearestTo(ring: Spot[], [x, y]: Spot): [number, number] {
  const far = ring.map(([u, v]) => Math.hypot(u - x, v - y));
  const best = Math.min(...far);
  return [far.indexOf(best), best];
}

/** Returns how far to the left something begins. */
const startOf = (ring: Spot[]): number => ring.reduce((least, [x]) => Math.min(least, x), Infinity);

/** Returns a way around all separate parts: around one, then on to the nearest one that is left. */
export function tour(tracing: Tracing, tolerance: number): Spot[] {
  const left = outlines(tracing, tolerance).toSorted((a, b) => startOf(a) - startOf(b));
  if (left.length < 2) return left[0] ?? [];
  const way: Spot[] = [];
  let place: Spot = [0, 0];
  for (let next = left.shift(); next; next = left.shift()) {
    const [first] = nearestTo(next, place);
    way.push(...next.slice(first), ...next.slice(0, first + 1));
    place = next[first];
    const from = place;
    left.sort((a, b) => nearestTo(a, from)[1] - nearestTo(b, from)[1]);
  }
  return way;
}

/** Returns a function that leaves out the points of a line that are nearly on the way between others. */
export function thinner(line: Spot[]): (tolerance: number) => Spot[] {
  const ranks = ranksOf(line);
  return (tolerance) => line.filter((_, i) => ranks[i] > tolerance);
}

/** Returns the closest line with at most so many points. */
export const closest = (
  most: number,
  { width, height }: Grid,
  line: (tolerance: number) => Spot[],
): Spot[] => line(finest(most, Math.max(width, height), (it) => line(it).length));
