// Puts a flat shape into the map: as a mesh with colours, as a path or as places (docs/builder.md).

import type { Coat, Item } from './data';
import type { Photo } from './photo/photo';
import { type Area, type Part, type Spot, boxOf, cut } from './shape';
import {
  type Ray,
  type Vec3,
  axes,
  dot,
  each,
  length,
  minus,
  plus,
  scale,
  turnOf,
} from './vectors';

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
  /** How many times as high as wide a cell is, if it is no square. */
  tall?: number;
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

/** A box. */
export interface Box {
  /** Its middle. */
  middle: Vec3;
  /** Its size. */
  size: Vec3;
  /** Its own directions, if it is turned. */
  axes?: [Vec3, Vec3, Vec3];
}

/** Centimetres between a shape and what is behind it. */
export const ROOM = 5;

const STEEP = 0.5;
const FLAT = 0.01;
const LAYERS = 8e-4;
const BEFORE = 5e-5;
const LEAST = 0.02;
const UP: Vec3 = [0, 0, 1];
const WAYS: [Vec3, Vec3, Vec3] = [[1, 0, 0], [0, 1, 0], UP];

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

/** Returns the side of a block that somebody sees best, and its width and height, if any side of it faces them. */
export function sideOf(
  { middle, size, axes: own }: Item,
  eyes: Vec3,
): { aim: Aim; wall: [number, number] } | null {
  const sides = own.flatMap((axis, i) => [-1, 1].map((sign) => ({ i, out: scale(axis, sign) })));
  const seen = sides.flatMap(({ i, out }) => {
    const place = plus(middle, out, size[i] / 2);
    const sight = minus(eyes, place);
    const others = [0, 1, 2].filter((other) => other !== i);
    const [wide, high] = others.toSorted((a, b) => Math.abs(own[a][2]) - Math.abs(own[b][2]));
    const share = (size[wide] * size[high] * dot(out, sight)) / Math.max(length(sight), 1) ** 3;
    if (Math.abs(out[2]) >= STEEP || share <= 0) return [];
    const aim = { place, yaw: Math.atan2(-out[1], -out[0]), isTop: false };
    return [{ aim, wall: [size[wide], size[high]] as [number, number], share }];
  });
  const [best] = seen.toSorted((a, b) => b.share - a.share);
  return best ? { aim: best.aim, wall: best.wall } : null;
}

/** Returns the box around the corners of a mesh. */
export function boxAround(coats: Coat[]): Box | null {
  const corners = coats.flatMap((coat) => coat.corners);
  if (!corners.length) return null;
  const end = (axis: number, pick: (a: number, b: number) => number): number =>
    corners.reduce((best, corner) => pick(best, corner[axis]), corners[0][axis]);
  const low = [0, 1, 2].map((axis) => end(axis, Math.min)) as Vec3;
  const high = [0, 1, 2].map((axis) => end(axis, Math.max)) as Vec3;
  return { middle: scale(plus(low, high), 0.5), size: minus(high, low) };
}

/** Returns where a place goes if it moves, grows and turns with an item that had this box once. */
export function carried({ middle, size, axes: own }: Item, box: Box, place: Vec3): Vec3 {
  const from = minus(place, box.middle);
  const by = box.size.map((old, i) => (old > FLAT ? size[i] / old : 1));
  return own.reduce((sum, axis, i) => plus(sum, axis, from[i] * by[i]), middle);
}

/** Returns the middle, the size and the turn of a new mesh that takes the place of an item that had a box once. */
export const inPlaceOf = (item: Item, old: Box, box: Box): [Vec3, Vec3, Vec3] => [
  carried(item, old, box.middle),
  box.size.map((size, i) =>
    old.size[i] > FLAT ? (size * item.size[i]) / old.size[i] : size,
  ) as Vec3,
  item.turn,
];

/** Returns how many times as long something is now. What was flat has no share. */
const share = (now: number, before: number): number => (before > FLAT ? now / before : 1);

/** Returns an item and the box that it had once as if that was not turned. Something flat grows as much in its depth. */
export function plain(item: Item, box: Box): { item: Item; box: Box } {
  const { middle, size, axes: own } = box;
  if (!own) return { item, box };
  const deep = size[0] > FLAT ? 0 : 1;
  const by = [deep, 1, 2].map((axis) => share(item.size[axis], size[axis]));
  const from: Vec3 = [0, 0, 0];
  const ways = WAYS.map((way) =>
    own.reduce((sum, axis, i) => plus(sum, item.axes[i], dot(axis, way) * by[i]), from),
  );
  const around = each(from, (_, i) =>
    own.reduce((sum, axis, k) => sum + Math.abs(dot(axis, WAYS[i])) * size[k], 0),
  );
  const turned = ways.map((way) => scale(way, 1 / length(way))) as [Vec3, Vec3, Vec3];
  return {
    item: {
      ...item,
      size: each(around, (long, i) => long * length(ways[i])),
      axes: turned,
      turn: turnOf(turned),
    },
    box: { middle, size: around },
  };
}

/** Returns an item without a turn in the place of a box, as much larger than that as somebody has made it before. */
export function upright(item: Item, old: Box, box: Box, isTop: boolean): Item {
  const across = share(Math.hypot(...item.size.slice(0, 2)), Math.hypot(...old.size.slice(0, 2)));
  const up = share(item.size[2], old.size[2]);
  const [wide, deep, high] = box.size;
  return {
    ...item,
    middle: plus(box.middle, UP, isTop ? ((up - 1) * high) / 2 : 0),
    size: [wide * across, deep * across, high * up],
    turn: [0, 0, 0],
    axes: WAYS,
  };
}

/** Returns where an item has its middle if it keeps its turn and comes to what somebody looks at. */
export function inFrontOf({ size, axes: own }: Item, aim: Aim): Vec3 {
  const long = (way: Vec3): number =>
    own.reduce((sum, axis, i) => sum + Math.abs(dot(axis, way)) * size[i], 0);
  const [ahead] = axes({ yaw: aim.yaw, pitch: 0 });
  return middleOf(aim, long(UP), aim.isTop ? 0 : long(ahead) / 2 + ROOM);
}

/** Returns where a shape has its middle, so that it stands on the ground or is a bit in front of a wall. */
export function middleOf({ place, yaw, isTop }: Aim, height: number, gap: number): Vec3 {
  const [ahead] = axes({ yaw, pitch: 0 });
  return isTop ? plus(place, UP, height / 2 + gap) : plus(place, ahead, -gap);
}

/** Returns the place of a point of a shape, some centimetres behind its front. */
export function placeAt(
  { middle, yaw, size, centre, tall = 1 }: Frame,
  [x, y]: Spot,
  depth = 0,
): Vec3 {
  const [ahead, right] = axes({ yaw, pitch: 0 });
  const across = plus(middle, right, (x - centre[0]) * size);
  return plus(plus(across, UP, (centre[1] - y) * size * tall), ahead, depth);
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

  /** Adds the front of an area some centimetres behind the one of the shape, and its back if it has a thickness. */
  face(area: Area, depth: number, thickness: number): void {
    const [spots, triangles] = cut(area);
    const back = triangles.map(([a, b, c]): [number, number, number] => [a, c, b]);
    this.add(
      spots,
      spots.map(() => depth),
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

/** Returns the centimetres between two layers. All together are so thin that the shape still counts as flat. */
function gapOf(parts: Part[], { size, tall = 1 }: Frame): number {
  const count = parts.reduce(
    (most, { levels }) => levels.reduce((a, b) => Math.max(a, b), most),
    0,
  );
  const [low, high] = boxOf(parts.flatMap(({ areas }) => areas.flatMap(([ring]) => ring)));
  const longest = Math.max(high[0] - low[0], (high[1] - low[1]) * tall) * size;
  return (LAYERS * longest) / Math.max(count, 1);
}

/** Turns areas into a mesh for each colour. Without a thickness, it only has a front, with its layers before each other. */
export function coatsOf(parts: Part[], frame: Frame, thickness: number): Coat[] {
  const edges = new Set<string>();
  const areas = parts.flatMap((part) => part.areas);
  if (thickness) for (const area of areas) eachEdge(area, (a, b) => edges.add(edge(a, b)));
  const gap = gapOf(parts, frame);
  return parts.map((part) => {
    const mesh = new Mesh(part.colour, frame);
    for (const [i, area] of part.areas.entries()) {
      mesh.face(area, -gap * part.levels[i], thickness);
      if (!thickness) continue;
      eachEdge(area, (a, b) => {
        if (!edges.has(edge(b, a))) mesh.side(a, b, thickness);
      });
    }
    return mesh.coat;
  });
}

/** Turns a photo into a mesh for each tint, where a cell of the photo has so many cells of the frame. Its dots are just before
 * everything else. */
export function photoCoats({ width, height, layers }: Photo, frame: Frame, by: number): Coat[] {
  const longest = Math.max(width, height * (frame.tall ?? 1)) * by * frame.size;
  const before = -Math.max(BEFORE * longest, LEAST);
  return layers
    .filter(({ index }) => index.length)
    .map(({ colour, spots, light, index, first }) => ({
      colour,
      light,
      corners: light.map((_, i) =>
        placeAt(frame, [spots[i * 2] * by, spots[i * 2 + 1] * by], i < first ? 0 : before),
      ),
      triangles: Array.from({ length: index.length / 3 }, (_, i): [number, number, number] => [
        index[i * 3],
        index[i * 3 + 2],
        index[i * 3 + 1],
      ]),
    }));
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
