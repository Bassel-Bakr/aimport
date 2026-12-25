// Triangles that cover a rectangle without gaps (docs/builder.md, "Photos").

/** The points and triangles of a mesh, as they are sent to another worker. */
export interface Net {
  /** How far each point is to the right. */
  xs: Int32Array;
  /** How far each point is down. */
  ys: Int32Array;
  /** The numbers of the three points of each triangle, clockwise. */
  corners: Int32Array;
}

const STRIP = 24;
const NONE = -1;

/** The next corner of a triangle. */
const after = (corner: number): number => (corner + 1) % 3;

/** Returns in which strip of the rectangle a place is. */
const strip = ([x]: [number, number]): number => Math.floor(x / STRIP);

/** Triangles that know their neighbours. */
export class Mesh {
  /** How far each point is to the right. */
  readonly xs: Int32Array;
  /** How far each point is down. */
  readonly ys: Int32Array;
  /** The points of the triangles, three for each, clockwise. */
  readonly corners: Int32Array;
  /** The triangle behind the edge from each corner to the next one, or a negative number at the rim. */
  readonly beside: Int32Array;
  /** Count of the points. */
  points = 0;
  /** Count of the triangles. */
  triangles = 0;
  /** The triangles that the last new point changed. */
  readonly changed = new Set<number>();
  /** Triangles whose edges have to be looked at. */
  private readonly open: number[] = [];
  /** The triangle where the last point was found. */
  private last = 0;

  /** Covers a rectangle with two triangles, and has room for so many points. */
  constructor(
    readonly width: number,
    readonly height: number,
    readonly room: number,
  ) {
    this.xs = new Int32Array(room);
    this.ys = new Int32Array(room);
    this.corners = new Int32Array(room * 6);
    this.beside = new Int32Array(room * 6).fill(NONE);
    for (const [x, y] of [
      [0, 0],
      [width, 0],
      [width, height],
      [0, height],
    ]) {
      this.point(x, y);
    }
    this.set(this.triangles++, [0, 1, 2], [NONE, NONE, 1]);
    this.set(this.triangles++, [0, 2, 3], [0, NONE, NONE]);
  }

  /** Adds a point without a triangle. */
  private point(x: number, y: number): number {
    this.xs[this.points] = x;
    this.ys[this.points] = y;
    return this.points++;
  }

  /** Gives a triangle its points and neighbours. */
  private set(
    at: number,
    points: [number, number, number],
    beside: [number, number, number],
  ): void {
    this.corners.set(points, at * 3);
    this.beside.set(beside, at * 3);
  }

  /** Lets a triangle have another neighbour in the place of an old one. */
  private relink(at: number, from: number, to: number): void {
    if (at >= 0) this.beside[at * 3 + this.side(at, from)] = to;
  }

  /** Returns the edge of a triangle behind which another one is. */
  side(at: number, other: number): number {
    const first = at * 3;
    if (this.beside[first] === other) return 0;
    return this.beside[first + 1] === other ? 1 : 2;
  }

  /** Returns twice the surface of a triangle, which is negative if its points are in the wrong order. */
  cross(a: number, b: number, c: number): number {
    const { xs, ys } = this;
    return (xs[b] - xs[a]) * (ys[c] - ys[a]) - (ys[b] - ys[a]) * (xs[c] - xs[a]);
  }

  /** Tells whether a point is in the circle through three others. */
  private isAround(a: number, b: number, c: number, point: number): boolean {
    const { xs, ys } = this;
    const [ax, ay] = [xs[a] - xs[point], ys[a] - ys[point]];
    const [bx, by] = [xs[b] - xs[point], ys[b] - ys[point]];
    const [cx, cy] = [xs[c] - xs[point], ys[c] - ys[point]];
    return (
      (ax * ax + ay * ay) * (bx * cy - cx * by) -
        (bx * bx + by * by) * (ax * cy - cx * ay) +
        (cx * cx + cy * cy) * (ax * by - bx * ay) >
      0
    );
  }

  /** Returns the four points around an edge: its ends, and the ones across from it in both triangles. */
  around(at: number, edge: number): [number, number, number, number] {
    const other = this.beside[at * 3 + edge];
    const across = this.corners[other * 3 + ((this.side(other, at) + 2) % 3)];
    const first = at * 3;
    return [
      this.corners[first + edge],
      this.corners[first + after(edge)],
      this.corners[first + ((edge + 2) % 3)],
      across,
    ];
  }

  /** Turns the edge between two triangles, so that it connects the other two points. Returns the second triangle. */
  flip(at: number, edge: number): number {
    const other = this.beside[at * 3 + edge];
    const back = this.side(other, at);
    const [a, b, c, d] = this.around(at, edge);
    const { beside } = this;
    const [bc, ca] = [beside[at * 3 + after(edge)], beside[at * 3 + ((edge + 2) % 3)]];
    const [ad, db] = [beside[other * 3 + after(back)], beside[other * 3 + ((back + 2) % 3)]];
    this.set(at, [c, a, d], [ca, ad, other]);
    this.set(other, [c, d, b], [at, db, bc]);
    this.relink(ad, other, at);
    this.relink(bc, at, other);
    return other;
  }

  /** Flips edges around a new point until no other point is in the circle of a triangle. */
  private settle(point: number): void {
    for (let at = this.open.pop(); at !== undefined; at = this.open.pop()) {
      this.changed.add(at);
      const first = at * 3;
      const own = [0, 1, 2].find((corner) => this.corners[first + corner] === point) ?? 0;
      const edge = after(own);
      if (this.beside[first + edge] < 0) continue;
      const [a, b, c, d] = this.around(at, edge);
      if (this.isAround(a, b, c, d)) this.open.push(at, this.flip(at, edge));
    }
  }

  /** Puts a point into a triangle, or on one of its edges. Tells whether there was room for it. */
  insert(at: number, x: number, y: number): boolean {
    const [a, b, c] = this.corners.subarray(at * 3, at * 3 + 3);
    const point = this.point(x, y);
    const sides = [this.cross(a, b, point), this.cross(b, c, point), this.cross(c, a, point)];
    const edges = sides.filter((side) => side === 0).length;
    if (edges > 1 || sides.some((side) => side < 0)) {
      this.points--;
      return false;
    }
    this.changed.clear();
    if (edges) this.halve(at, sides.indexOf(0), point);
    else this.split(at, point);
    this.settle(point);
    return true;
  }

  /** Makes three triangles of one with a point in it. */
  private split(at: number, point: number): void {
    const [a, b, c] = this.corners.subarray(at * 3, at * 3 + 3);
    const [ab, bc, ca] = this.beside.subarray(at * 3, at * 3 + 3);
    const [second, third] = [this.triangles++, this.triangles++];
    this.set(at, [a, b, point], [ab, second, third]);
    this.set(second, [b, c, point], [bc, third, at]);
    this.set(third, [c, a, point], [ca, at, second]);
    this.relink(bc, at, second);
    this.relink(ca, at, third);
    this.open.push(at, second, third);
  }

  /** Makes two triangles of each one beside an edge with a point on it. */
  private halve(at: number, edge: number, point: number): void {
    const other = this.beside[at * 3 + edge];
    const first = at * 3;
    const [a, b, c] = [0, 1, 2].map((corner) => this.corners[first + ((edge + corner) % 3)]);
    const [bc, ca] = [1, 2].map((corner) => this.beside[first + ((edge + corner) % 3)]);
    const second = this.triangles++;
    this.relink(bc, at, second);
    this.open.push(at, second);
    if (other < 0) {
      this.set(at, [a, point, c], [NONE, second, ca]);
      this.set(second, [point, b, c], [NONE, bc, at]);
      return;
    }
    const back = this.side(other, at);
    const d = this.corners[other * 3 + ((back + 2) % 3)];
    const [ad, db] = [1, 2].map((corner) => this.beside[other * 3 + ((back + corner) % 3)]);
    const third = this.triangles++;
    this.set(at, [a, point, c], [other, second, ca]);
    this.set(second, [point, b, c], [third, bc, at]);
    this.set(other, [a, d, point], [ad, third, at]);
    this.set(third, [d, b, point], [db, second, other]);
    this.relink(db, other, third);
    this.open.push(other, third);
  }

  /** Finds the triangle in which a place is, from the one where the last place was. */
  private find(x: number, y: number): number {
    const { xs, ys, corners } = this;
    let at = this.last;
    const isOutside = (edge: number): boolean => {
      const [a, b] = [corners[at * 3 + edge], corners[at * 3 + after(edge)]];
      return (xs[b] - xs[a]) * (y - ys[a]) - (ys[b] - ys[a]) * (x - xs[a]) < 0;
    };
    for (let steps = 0; steps < this.triangles; steps++) {
      const edge = isOutside(0) ? 0 : isOutside(1) ? 1 : isOutside(2) ? 2 : NONE;
      if (edge < 0) break;
      at = this.beside[at * 3 + edge];
    }
    this.last = at;
    return at;
  }

  /** Adds points at some places, each beside the one before it if possible. */
  add(places: [number, number][]): void {
    const sorted = places.toSorted((a, b) => {
      const [i, j] = [strip(a), strip(b)];
      return i - j || (i % 2 ? b[1] - a[1] : a[1] - b[1]) || a[0] - b[0];
    });
    for (const [x, y] of sorted) this.insert(this.find(x, y), x, y);
  }

  /** Lists the triangles around a point, or nothing if it is at the rim. */
  fan(point: number, from: number, list: number[]): boolean {
    list.length = 0;
    let at = from;
    do {
      list.push(at);
      const first = at * 3;
      const own = this.corners[first] === point ? 0 : this.corners[first + 1] === point ? 1 : 2;
      at = this.beside[first + ((own + 2) % 3)];
    } while (at >= 0 && at !== from);
    return at === from;
  }

  /** Returns what another worker needs to know. */
  net(): Net {
    return {
      xs: this.xs.slice(0, this.points),
      ys: this.ys.slice(0, this.points),
      corners: this.corners.slice(0, this.triangles * 3),
    };
  }

  /** Makes a mesh again. */
  static of(width: number, height: number, room: number, { xs, ys, corners }: Net): Mesh {
    const mesh = new Mesh(width, height, Math.max(room, xs.length));
    mesh.xs.set(xs);
    mesh.ys.set(ys);
    mesh.corners.set(corners);
    mesh.points = xs.length;
    mesh.triangles = corners.length / 3;
    const edges = new Map<number, number>();
    for (let i = 0; i < corners.length; i++) {
      const [a, b] = [corners[i], corners[i - (i % 3) + after(i % 3)]];
      const back = edges.get(b * xs.length + a);
      mesh.beside[i] = back === undefined ? NONE : Math.floor(back / 3);
      if (back !== undefined) mesh.beside[back] = Math.floor(i / 3);
      edges.set(a * xs.length + b, i);
    }
    return mesh;
  }
}
