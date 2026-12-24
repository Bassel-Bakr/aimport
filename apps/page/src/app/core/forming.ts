// Puts a flat shape into the map: as a mesh with colours, as a path or as places (docs/builder.md).

import type { Coat, Item } from './data';
import { type Area, type Part, type Spot, cut } from './shape';
import { type Ray, type Vec3, axes, dot, length, minus, plus, scale } from './vectors';

/** Where a flat shape stands in the map. */
export interface Frame {
  /** The point that is its middle there. */
  middle: Vec3;
  /** How far somebody who sees it from the front is turned to the right, in radians. */
  yaw: number;
  /** Centimetres of a cell. */
  size: number;
  /** The middle of the shape in cells. */
  centre: Spot;
}

/** What somebody looks at in the map. */
export interface Aim {
  /** The place. */
  place: Vec3;
  /** How far who looks at it is turned to the right, in radians. */
  yaw: number;
  /** Whether it is the top of something. */
  isTop: boolean;
}

const STEEP = 0.5;
const UP: Vec3 = [0, 0, 1];

/** Returns the way out of the side of an item on which a point lies. */
function wayOut({ middle, size, axes: own }: Item, point: Vec3): Vec3 {
  const from = minus(point, middle);
  const shares = own.map((axis, i) => dot(axis, from) / Math.max(size[i] / 2, 1));
  const far = shares.map(Math.abs);
  const side = far.indexOf(Math.max(...far));
  return scale(own[side], Math.sign(shares[side]) || 1);
}

/** Says how something new has to stand where a ray ends: flat on a wall, or towards the eyes of the player. */
export function aimAt(ray: Ray, far: number, item: Item | null, eyes: Vec3): Aim {
  const place = plus(ray.from, ray.way, far);
  const out = item ? wayOut(item, place) : null;
  const isWall = !!out && Math.abs(out[2]) < STEEP;
  const sight = minus(place, eyes);
  const flat = length([sight[0], sight[1], 0]) > 1 ? sight : ray.way;
  const [x, y] = isWall ? scale(out, -1) : flat;
  return { place, yaw: Math.atan2(y, x), isTop: !!out && out[2] >= STEEP };
}

/** Returns where a shape has its middle, so that it stands on the ground or is a bit in front of a wall. */
export function middleOf({ place, yaw, isTop }: Aim, height: number, gap: number): Vec3 {
  const [ahead] = axes({ yaw, pitch: 0 });
  return isTop ? plus(place, UP, height / 2 + gap) : plus(place, ahead, -gap);
}

/** Returns the place of a point of a shape, some centimetres behind its front. */
export function placeAt({ middle, yaw, size, centre }: Frame, [x, y]: Spot, depth = 0): Vec3 {
  const [ahead, right] = axes({ yaw, pitch: 0 });
  const across = plus(middle, right, (x - centre[0]) * size);
  return plus(plus(across, UP, (centre[1] - y) * size), ahead, depth);
}

/** Names an edge of an area. */
const edge = (from: Spot, to: Spot): string => `${from.join()}|${to.join()}`;

/** Calls something with each edge of an area. */
function eachEdge(area: Area, call: (from: Spot, to: Spot) => void): void {
  for (const ring of area) ring.forEach((spot, i) => call(spot, ring[(i + 1) % ring.length]));
}

/** Collects the corners and triangles of a colour. */
class Mesh {
  /** What it collected. */
  readonly coat: Coat;

  /** Knows the colour and the place. */
  constructor(
    colour: string,
    private readonly frame: Frame,
  ) {
    this.coat = { colour, corners: [], triangles: [] };
  }

  /** Adds a piece. Its triangles are clockwise for who sees them, but the games want them the other way round. */
  add(spots: Spot[], depth: number[], triangles: [number, number, number][]): void {
    const first = this.coat.corners.length;
    this.coat.corners.push(...spots.map((spot, i) => placeAt(this.frame, spot, depth[i])));
    for (const [a, b, c] of triangles) this.coat.triangles.push([first + a, first + c, first + b]);
  }

  /** Adds the front of an area, and its back too if it has a thickness. */
  face(area: Area, thickness: number): void {
    const [spots, triangles] = cut(area);
    const back = triangles.map(([a, b, c]): [number, number, number] => [a, c, b]);
    this.add(
      spots,
      spots.map(() => 0),
      triangles,
    );
    if (thickness) {
      this.add(
        spots,
        spots.map(() => thickness),
        back,
      );
    }
  }

  /** Adds the side behind an edge, which has its area on the right. */
  side(from: Spot, to: Spot, thickness: number): void {
    this.add(
      [from, to, to, from],
      [0, 0, thickness, thickness],
      [
        [0, 2, 1],
        [0, 3, 2],
      ],
    );
  }
}

/** Turns areas into a mesh for each colour. Without a thickness, it only has a front. */
export function coatsOf(parts: Part[], frame: Frame, thickness: number): Coat[] {
  const edges = new Set<string>();
  const areas = parts.flatMap((part) => part.areas);
  if (thickness) for (const area of areas) eachEdge(area, (a, b) => edges.add(edge(a, b)));
  return parts.map((part) => {
    const mesh = new Mesh(part.colour, frame);
    for (const area of part.areas) {
      mesh.face(area, thickness);
      if (!thickness) continue;
      eachEdge(area, (a, b) => {
        if (!edges.has(edge(b, a))) mesh.side(a, b, thickness);
      });
    }
    return mesh.coat;
  });
}

/** Returns the closed line along which a bot goes: around an outline, or along a line and the same way back. */
export function roundTrip(line: Spot[], isClosed: boolean): Spot[] {
  if (isClosed || line.length < 2) return line;
  const [[x, y], [u, v]] = line;
  const whole = line.length > 2 ? line : [line[0], [(x + u) / 2, (y + v) / 2] as Spot, line[1]];
  return [...whole, ...whole.slice(1, -1).toReversed()];
}

/** Returns how long a closed line is. */
export const lengthOf = (line: Spot[]): number =>
  line.reduce((sum, [x, y], i) => {
    const [u, v] = line[(i + 1) % line.length];
    return sum + Math.hypot(u - x, v - y);
  }, 0);

/** Returns a strip along a closed line as a shape. */
export function strip(line: Spot[], frame: Frame, colour: string, width: number): Coat {
  const mesh = new Mesh(colour, frame);
  const seen = new Set<string>();
  eachEdge([line], (a, b) => {
    const long = Math.hypot(b[0] - a[0], b[1] - a[1]);
    if (!long || seen.has(edge(b, a))) return;
    seen.add(edge(a, b));
    const half = width / 2 / frame.size / long;
    const [x, y] = [(b[0] - a[0]) * half, (b[1] - a[1]) * half];
    const corners: Spot[] = [
      [a[0] - x + y, a[1] - y - x],
      [b[0] + x + y, b[1] + y - x],
      [b[0] + x - y, b[1] + y + x],
      [a[0] - x - y, a[1] - y + x],
    ];
    mesh.add(
      corners,
      [0, 0, 0, 0],
      [
        [0, 1, 2],
        [0, 2, 3],
      ],
    );
  });
  return mesh.coat;
}
