// Paints a picture with triangles, and improves them by a genetic search (docs/builder.md, "Photos").

import { Dice } from './dice';
import { Fitter, Rows } from './fit';
import { FINE, LOWEST, type Picture, type Shades } from './light';
import { Mesh, type Net } from './mesh';
import { Queue } from './queue';

/** A version of the picture. */
export interface Version {
  /** Its triangles. */
  net: Net;
  /** For each point how far the triangles around it are off. */
  uses: Float32Array;
  /** How far all of it is off. One with too many vertices counts as worse. */
  cost: number;
  /** Count of its vertices. */
  vertices: number;
}

/** The vertices and triangles with one tint. */
export interface Part {
  /** How far each vertex is to the right and down, in cells. */
  spots: number[];
  /** The angle of the light at each vertex in degrees. */
  light: number[];
  /** The numbers of the three vertices of each triangle, clockwise. */
  index: number[];
}

/** A vertex that corners of some triangles share. */
interface Shared {
  /** The sum of their levels of light. */
  sum: number;
  /** Count of these corners. */
  count: number;
  /** Its number in its part. */
  number: number;
}

const ALIKE = 0.05;
const DONE = 1e-4;
const CALM = 0.35;
const CALM_ROUNDS = 3;
const FULL = 0.98;
const GROWTH = 0.3;
const TRIES = 200;
const FLIPS = 0.4;
const FAR = 4;
const FAR_SHARE = 0.3;
const SWEEPS = 2;
const DROPPED = 0.06;
const OVER = 10;
const ROOM = 1.3;
const SPARE = 64;
const CLIMBS = [8, 4, 2, 4, 2, 1];

/** Tells whether a place is not at the rim. */
const isInner = (at: number, end: number): boolean => at > 0 && at < end;

/** Paints a picture. */
export class Painter {
  /** What finds the tint and the light of a triangle. */
  private readonly fitter: Fitter;
  /** The triangles. */
  private mesh: Mesh;
  /** The tint of each triangle. */
  private readonly tints: Uint8Array;
  /** The level of light at the three corners of each triangle. */
  private readonly levels: Float32Array;
  /** How far each triangle is off. */
  private readonly off: Float64Array;
  /** The worst cell of each triangle. */
  private readonly worst: Int32Array;
  /** A triangle at each point. */
  private readonly homes: Int32Array;
  /** The triangles around a point. */
  private readonly fan: number[] = [];
  /** The tints of these while a point moves. */
  private readonly newTints = new Uint8Array(SPARE);
  /** Their levels. */
  private readonly newLevels = new Float32Array(SPARE * 3);
  /** How far they are off. */
  private readonly newOff = new Float64Array(SPARE);

  /** Knows the picture, the tints and how many vertices there may be. */
  constructor(
    private readonly picture: Picture,
    private readonly shades: Shades,
    private readonly most: number,
  ) {
    const room = Math.ceil(most * ROOM) + SPARE;
    this.fitter = new Fitter(picture, shades);
    this.mesh = new Mesh(picture.width, picture.height, room);
    this.tints = new Uint8Array(room * 2);
    this.levels = new Float32Array(room * 6);
    this.off = new Float64Array(room * 2);
    this.worst = new Int32Array(room * 4);
    this.homes = new Int32Array(room);
  }

  /** Fits a triangle, and returns how far it is off. */
  private measure(at: number): number {
    const { xs, ys, corners } = this.mesh;
    const [a, b, c] = [corners[at * 3], corners[at * 3 + 1], corners[at * 3 + 2]];
    return this.fitter.fit(xs[a], ys[a], xs[b], ys[b], xs[c], ys[c]);
  }

  /** Keeps what the last fit has found for a triangle. */
  private keep(at: number, off: number): void {
    const { fitter, mesh, homes } = this;
    this.off[at] = off;
    this.tints[at] = fitter.tint;
    this.levels.set(fitter.levels, at * 3);
    this.worst.set(fitter.worst, at * 2);
    for (let i = 0; i < 3; i++) homes[mesh.corners[at * 3 + i]] = at;
  }

  /** Fits all triangles. */
  private refit(): void {
    for (let at = 0; at < this.mesh.triangles; at++) this.keep(at, this.measure(at));
  }

  /** Returns how far all triangles are off. */
  private total(): number {
    let sum = 0;
    for (let at = 0; at < this.mesh.triangles; at++) sum += this.off[at];
    return sum;
  }

  /** Returns how bright a level of a tint looks. */
  private bright(tint: number, level: number): number {
    const { roots } = this.shades;
    const at = this.shades.at(tint, level);
    return (roots[at] + roots[at + 1] + roots[at + 2]) / 3;
  }

  /** Finds the vertices: corners at one place with the same tint and about the same light are one. */
  private vertices(): { count: number; owners: Shared[] } {
    const { corners, triangles } = this.mesh;
    const all = new Map<number, Shared[]>();
    const owners: Shared[] = [];
    let count = 0;
    for (let i = 0; i < triangles * 3; i++) {
      const tint = this.tints[Math.floor(i / 3)];
      const key = corners[i] * this.shades.tints.length + tint;
      const here = all.get(key) ?? [];
      all.set(key, here);
      const look = this.bright(tint, this.levels[i]);
      let own = here.find((it) => Math.abs(this.bright(tint, it.sum / it.count) - look) < ALIKE);
      if (!own) {
        own = { sum: 0, count: 0, number: -1 };
        here.push(own);
        count++;
      }
      own.sum += this.levels[i];
      own.count++;
      owners.push(own);
    }
    return { count, owners };
  }

  /** Lets triangles take the tint of their neighbours where that costs little, which saves vertices. */
  private calm(): void {
    const { mesh, fitter, tints } = this;
    const price = (CALM * this.total()) / Math.max(1, this.vertices().count);
    for (let round = 0; round < CALM_ROUNDS; round++) {
      for (let at = 0; at < mesh.triangles; at++) {
        fitter.bias.fill(price * 3);
        for (let i = 0; i < 3; i++) {
          const other = mesh.beside[at * 3 + i];
          if (other >= 0) fitter.bias[tints[other]] -= price;
        }
        this.keep(at, this.measure(at));
      }
    }
    fitter.bias.fill(0);
  }

  /** Puts a point into the worst triangle: at its worst cell, or in its middle. Tells whether it worked. */
  private refine(at: number): boolean {
    const { mesh, worst } = this;
    const { xs, ys, corners } = mesh;
    const [a, b, c] = corners.subarray(at * 3, at * 3 + 3);
    if (mesh.cross(a, b, c) <= 1) return false;
    const [x, y] = [worst[at * 2], worst[at * 2 + 1]];
    return (
      mesh.insert(at, x, y) ||
      mesh.insert(at, x + 1, y + 1) ||
      mesh.insert(at, x + 1, y) ||
      mesh.insert(at, x, y + 1) ||
      mesh.insert(
        at,
        Math.round((xs[a] + xs[b] + xs[c]) / 3),
        Math.round((ys[a] + ys[b] + ys[c]) / 3),
      )
    );
  }

  /** Adds points where the picture is furthest off, until there are enough vertices. */
  private grow(): void {
    const { mesh, off } = this;
    const queue = new Queue(off, mesh.triangles);
    const isFull = (): boolean => mesh.points >= mesh.room - 1;
    let count = this.vertices().count;
    while (count < this.most * FULL && !isFull()) {
      const missing = (this.most - count) / count;
      const wanted =
        mesh.points + Math.max(1, Math.floor(Math.min(1, missing) * mesh.points * GROWTH));
      while (mesh.points < wanted && !isFull()) {
        const at = queue.first();
        if (off[at] < DONE) return;
        if (this.refine(at)) {
          for (const changed of mesh.changed) {
            this.keep(changed, this.measure(changed));
            queue.put(changed);
          }
        } else {
          off[at] = 0;
          queue.put(at);
        }
      }
      count = this.vertices().count;
    }
  }

  /** Flips an edge if that brings the picture closer. */
  private flip(at: number, edge: number): void {
    const { mesh, fitter, off } = this;
    const other = mesh.beside[at * 3 + edge];
    if (other < 0) return;
    const { xs, ys } = mesh;
    const [a, b, c, d] = mesh.around(at, edge);
    if (mesh.cross(c, a, d) <= 0 || mesh.cross(c, d, b) <= 0) return;
    const before = off[at] + off[other];
    const one = fitter.fit(xs[c], ys[c], xs[a], ys[a], xs[d], ys[d]);
    if (one >= before) return;
    const two = fitter.fit(xs[c], ys[c], xs[d], ys[d], xs[b], ys[b]);
    if (one + two >= before - 1e-9) return;
    mesh.flip(at, edge);
    this.keep(other, two);
    this.keep(at, this.measure(at));
  }

  /** Looks at all edges. */
  private sweep(): void {
    for (let i = 0; i < this.mesh.triangles * 3; i++) this.flip(Math.floor(i / 3), i % 3);
  }

  /** Moves a point if that brings the picture closer. */
  private move(point: number, dx: number, dy: number): void {
    const { mesh, fan, off } = this;
    const { xs, ys, width, height } = mesh;
    const [x, y] = [xs[point], ys[point]];
    if (!isInner(x, width) || !isInner(y, height)) return;
    if (!isInner(x + dx, width) || !isInner(y + dy, height)) return;
    if (!mesh.fan(point, this.homes[point], fan) || fan.length > SPARE) return;
    let before = 0;
    for (const at of fan) before += off[at];
    xs[point] = x + dx;
    ys[point] = y + dy;
    if (this.tryFan(before)) return;
    xs[point] = x;
    ys[point] = y;
  }

  /** Fits the triangles around a point that has moved, and keeps them if they are closer than before. */
  private tryFan(before: number): boolean {
    const { mesh, fan, fitter, newOff, newTints, newLevels } = this;
    const { corners } = mesh;
    for (const at of fan) {
      if (mesh.cross(corners[at * 3], corners[at * 3 + 1], corners[at * 3 + 2]) <= 0) return false;
    }
    let sum = 0;
    for (let i = 0; i < fan.length; i++) {
      newOff[i] = this.measure(fan[i]);
      sum += newOff[i];
      if (sum >= before - 1e-9) return false;
      newTints[i] = fitter.tint;
      newLevels.set(fitter.levels, i * 3);
    }
    for (let i = 0; i < fan.length; i++) {
      this.off[fan[i]] = newOff[i];
      this.tints[fan[i]] = newTints[i];
      this.levels.set(newLevels.subarray(i * 3, i * 3 + 3), fan[i] * 3);
    }
    return true;
  }

  /** Moves points and flips edges at random for so many milliseconds, and keeps what brings the picture closer. */
  private wander(time: number, dice: Dice): void {
    const from = performance.now();
    while (performance.now() - from < time) {
      for (let i = 0; i < TRIES; i++) {
        if (dice.next() < FLIPS) {
          this.flip(dice.below(this.mesh.triangles), dice.below(3));
          continue;
        }
        const far = dice.next() < FAR_SHARE ? FAR : 1;
        const step = (): number => dice.below(far * 2 + 1) - far;
        this.move(dice.below(this.mesh.points), step(), step());
      }
    }
  }

  /** Returns the version that the triangles are now. */
  private version(): Version {
    const { mesh, off } = this;
    const uses = new Float32Array(mesh.points);
    for (let i = 0; i < mesh.triangles * 3; i++) uses[mesh.corners[i]] += off[Math.floor(i / 3)];
    const vertices = this.vertices().count;
    const over = Math.max(0, vertices / this.most - 1);
    return { net: mesh.net(), uses, cost: this.total() * (1 + OVER * over), vertices };
  }

  /** Makes a version by always improving the worst place, without a search. */
  first(): Version {
    this.refit();
    this.grow();
    for (let round = 0; round < CALM_ROUNDS; round++) {
      this.calm();
      this.grow();
    }
    this.calm();
    return this.version();
  }

  /** Takes over a version. */
  load({ net }: Version): void {
    this.mesh = Mesh.of(this.picture.width, this.picture.height, this.mesh.room, net);
    this.refit();
  }

  /** Improves a version for so many milliseconds. */
  polish(version: Version, time: number, dice: Dice): Version {
    this.load(version);
    this.wander(time, dice);
    this.calm();
    return this.version();
  }

  /** Mixes two versions: one part of the picture comes from the first one, the rest from the other. The points that
   * matter least are left out, and others come where the picture is furthest off. */
  cross(one: Version, other: Version, time: number, dice: Dice): Version {
    const { width, height } = this.picture;
    const angle = dice.next() * 2 * Math.PI;
    const [x, y] = [dice.next() * width, dice.next() * height];
    const [right, down] = [Math.cos(angle), Math.sin(angle)];
    const isFirst = (px: number, py: number): boolean => (px - x) * right + (py - y) * down > 0;
    const own = this.placesOf(one, isFirst);
    const all = own.concat(this.placesOf(other, (px, py) => !isFirst(px, py)));
    const sorted = all.toSorted((a, b) => b.use - a.use);
    const share = Math.min(1, (this.most * FULL) / Math.max(one.vertices, 1));
    const count = Math.min(sorted.length, one.net.xs.length * share) * (1 - DROPPED * dice.next());
    this.mesh = new Mesh(width, height, this.mesh.room);
    this.mesh.add(sorted.slice(0, count).map(({ place }) => place));
    this.refit();
    for (let i = 0; i < SWEEPS; i++) this.sweep();
    this.grow();
    this.wander(time, dice);
    this.calm();
    return this.version();
  }

  /** Returns the points of a part of a version, except the corners of the picture, and how much each one matters. */
  private placesOf(
    { net, uses }: Version,
    isThere: (x: number, y: number) => boolean,
  ): { place: [number, number]; use: number }[] {
    return Array.from(net.xs, (x, i) => ({
      place: [x, net.ys[i]] as [number, number],
      use: uses[i],
    })).filter(({ place }, i) => i > 3 && isThere(...place));
  }

  /** Returns the vertices and triangles of each tint, with the best light at each vertex. */
  parts(): Part[] {
    const { mesh, tints } = this;
    const parts = this.shades.tints.map((): Part => ({ spots: [], light: [], index: [] }));
    this.vertices().owners.forEach((own, i) => {
      const part = parts[tints[Math.floor(i / 3)]];
      if (own.number < 0) {
        own.number = part.light.length;
        const point = mesh.corners[i];
        part.spots.push(mesh.xs[point], mesh.ys[point]);
        part.light.push(Math.round(own.sum / own.count));
      }
      part.index.push(own.number);
    });
    parts.forEach((part, tint) => this.climb(part, tint));
    return parts.map((part) => ({
      ...part,
      light: part.light.map((level) => LOWEST + level / FINE),
    }));
  }

  /** Makes each vertex of a part brighter or darker as long as that helps. */
  private climb({ spots, light, index }: Part, tint: number): void {
    const uses = light.map((): number[] => []);
    index.forEach((vertex, i) => uses[vertex].push(Math.floor(i / 3)));
    const cost = (vertex: number): number =>
      uses[vertex].reduce((sum, at) => {
        const own = index.slice(at * 3, at * 3 + 3);
        return sum + offOf(own, { spots, light }, tint, this.picture, this.shades);
      }, 0);
    for (const step of CLIMBS) {
      light.forEach((level, vertex) => {
        const before = cost(vertex);
        for (const way of [step, -step]) {
          light[vertex] = Math.min(this.shades.levels - 1, Math.max(0, level + way));
          if (cost(vertex) < before) return;
        }
        light[vertex] = level;
      });
    }
  }
}

/** The rows of the triangles that are looked at. */
const rows = new Rows();

/** Calls something with each cell of a triangle and the level of light there. */
export function eachCell(
  own: number[],
  { spots, light }: Pick<Part, 'spots' | 'light'>,
  call: (x: number, y: number, level: number) => void,
  end = { width: Infinity, height: Infinity },
): void {
  const x = own.map((vertex) => spots[vertex * 2]);
  const y = own.map((vertex) => spots[vertex * 2 + 1]);
  const [a, b, c] = own.map((vertex) => light[vertex]);
  const size = (x[1] - x[0]) * (y[2] - y[0]) - (y[1] - y[0]) * (x[2] - x[0]);
  if (size <= 0) return;
  const last = Math.min(end.height, Math.ceil(Math.max(...y)));
  for (let row = Math.max(0, Math.floor(Math.min(...y))); row < last; row++) {
    rows.find(row, x, y);
    const [low, high] = [Math.max(0, rows.low), Math.min(end.width, rows.high)];
    for (let cell = low; cell < high; cell++) {
      const [right, down] = [cell + 0.5 - x[0], row + 0.5 - y[0]];
      const u = (right * (y[2] - y[0]) - down * (x[2] - x[0])) / size;
      const v = ((x[1] - x[0]) * down - (y[1] - y[0]) * right) / size;
      call(cell, row, a + (b - a) * u + (c - a) * v);
    }
  }
}

/** Returns how far a triangle of a tint is off. */
function offOf(
  own: number[],
  part: Pick<Part, 'spots' | 'light'>,
  tint: number,
  { width, roots }: Picture,
  shades: Shades,
): number {
  let sum = 0;
  eachCell(own, part, (x, y, level) => {
    const at = shades.at(tint, level);
    const cell = (y * width + x) * 3;
    for (let c = 0; c < 3; c++) sum += (shades.roots[at + c] - roots[cell + c]) ** 2;
  });
  return sum;
}
