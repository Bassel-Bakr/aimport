// Points in shapes: spawn points and waypoints that somebody changes as one thing (docs/builder.md).

import type { Change, Item, Scene, Sheet } from './data';
import { ROOM, roundTrip } from './forming';
import type { Spot } from './shape';
import { type Vec3, axesOf, clamp, each, plus } from './vectors';

/** A shape that somebody can choose. */
export type FigureKind = 'line' | 'circle' | 'polygon' | 'box' | 'star' | 'wave' | 'spiral' | 'own';

/** Where the points of a shape are. */
export type Spread = 'edge' | 'corners' | 'filled';

/** A shape with points. */
export interface Figure {
  /** What the points are. */
  use: 'spawns' | 'path';
  /** Its shape. */
  kind: FigureKind;
  /** Count of the corners of a polygon, or of the tips of a star. */
  corners: number;
  /** The corners of a shape of one's own, from -0.5 to 0.5. */
  own: Spot[];
  /** Where the points are. */
  spread: Spread;
  /** How many points somebody wants. */
  count: number;
  /** Its middle. */
  middle: Vec3;
  /** Its width in centimetres. */
  width: number;
  /** Its height in centimetres. */
  height: number;
  /** Its turn in degrees: roll, pitch and yaw. */
  turn: Vec3;
  /** Whether other spawn points of the same bots go away. */
  isOnly: boolean;
  /** The bot that follows the points. */
  bot: string;
  /** Its speed in centimetres in a second. */
  speed: number;
}

/** A line, and whether its end leads back to its start. */
interface Outline {
  /** Its corners, to the right and up. */
  line: Spot[];
  /** Whether it is closed. */
  isClosed: boolean;
}

/** All shapes, each with its name, its icon and where its points can be. */
export const FIGURES: { kind: FigureKind; name: string; icon: string; spreads: Spread[] }[] = [
  { kind: 'line', name: 'Line', icon: 'icon-[lucide--minus]', spreads: ['edge'] },
  { kind: 'circle', name: 'Circle', icon: 'icon-[lucide--circle]', spreads: ['edge', 'filled'] },
  {
    kind: 'polygon',
    name: 'Polygon',
    icon: 'icon-[lucide--hexagon]',
    spreads: ['edge', 'corners', 'filled'],
  },
  {
    kind: 'box',
    name: 'Box',
    icon: 'icon-[lucide--square]',
    spreads: ['edge', 'corners', 'filled'],
  },
  {
    kind: 'star',
    name: 'Star',
    icon: 'icon-[lucide--star]',
    spreads: ['edge', 'corners', 'filled'],
  },
  { kind: 'wave', name: 'Wave', icon: 'icon-[lucide--audio-waveform]', spreads: ['edge'] },
  { kind: 'spiral', name: 'Spiral', icon: 'icon-[lucide--tornado]', spreads: ['edge'] },
  {
    kind: 'own',
    name: 'Your own',
    icon: 'icon-[lucide--pen-tool]',
    spreads: ['edge', 'corners', 'filled'],
  },
];

/** Fewest and most corners of a polygon, of a shape of one's own, and points of a shape. */
export const LIMITS = { corners: [3, 24], own: [3, 40], count: [1, 500], size: [10, 100_000] };

const ROUND = 64;
const INNER = 0.42;
const WAVES = 2;
const TURNS = 3;
const TRIES = 80;
const SHIFTS: Spot[] = [
  [0, 0],
  [0, 0.5],
  [0.5, 0],
  [0.5, 0.5],
];
const FEWEST_TURNS = 3;

/** Returns points from the first to the last share of a way, both included. */
const along = (count: number, spot: (share: number) => Spot): Spot[] =>
  Array.from({ length: count + 1 }, (_, i) => spot(i / count));

/** Returns a point at a share of a full turn from the top to the right. */
const around = (share: number, radius = 0.5): Spot => [
  radius * Math.sin(2 * Math.PI * share),
  radius * Math.cos(2 * Math.PI * share),
];

/** Returns some points of a closed line around the middle. */
const ring = (count: number, spot: (share: number, index: number) => Spot): Spot[] =>
  Array.from({ length: count }, (_, i) => spot(i / count, i));

/** Makes the line of each shape before it gets its size. */
const LINES: Record<FigureKind, (figure: Pick<Figure, 'corners' | 'own'>) => Outline> = {
  line: () => ({
    line: [
      [-0.5, 0],
      [0.5, 0],
    ],
    isClosed: false,
  }),
  circle: () => ({ line: ring(ROUND, (share) => around(share)), isClosed: true }),
  polygon: ({ corners }) => ({ line: ring(corners, (share) => around(share)), isClosed: true }),
  box: () => ({
    line: [
      [-0.5, 0.5],
      [0.5, 0.5],
      [0.5, -0.5],
      [-0.5, -0.5],
    ],
    isClosed: true,
  }),
  star: ({ corners }) => ({
    line: ring(corners * 2, (share, i) => around(share, i % 2 ? INNER / 2 : 0.5)),
    isClosed: true,
  }),
  wave: () => ({
    line: along(ROUND * 2, (share) => [share - 0.5, Math.sin(2 * Math.PI * WAVES * share) / 2]),
    isClosed: false,
  }),
  spiral: () => ({
    line: along(ROUND * TURNS, (share) => around(share * TURNS, share / 2)),
    isClosed: false,
  }),
  own: ({ own }) => ({ line: own, isClosed: true }),
};

/** Returns the lowest and the highest number of a line on an axis. */
const endsOf = (line: Spot[], axis: 0 | 1): [number, number] => {
  const values = line.map((spot) => spot[axis]);
  return [Math.min(...values), Math.max(...values)];
};

/** Returns the line of a shape in centimetres around its middle. It fills its width and height, but one's own keeps its room. */
export function outlineOf(figure: Omit<Figure, 'middle' | 'turn'>): Outline {
  const { line, isClosed } = LINES[figure.kind](figure);
  const fit = (axis: 0 | 1, size: number) => {
    const [low, high] = figure.kind === 'own' ? [-0.5, 0.5] : endsOf(line, axis);
    const by = high - low > 0 ? size / (high - low) : 0;
    return (value: number): number => (value - (low + high) / 2) * by;
  };
  const [x, y] = [fit(0, figure.width), fit(1, figure.height)];
  return { line: line.map((spot): Spot => [x(spot[0]), y(spot[1])]), isClosed };
}

/** Returns how many times as high as wide a shape is if nobody stretches it. */
export function shareOf(figure: Pick<Figure, 'kind' | 'corners' | 'own'>): number {
  if (figure.kind === 'line' || figure.kind === 'own') return 1;
  if (figure.kind === 'wave') return 0.3;
  const { line } = LINES[figure.kind](figure);
  const [wide, high] = ([0, 1] as const).map((axis) => {
    const [low, top] = endsOf(line, axis);
    return top - low;
  });
  return high / wide;
}

/** Returns points on a line with the same way from each one to the next. Those of an open line are also at its ends. */
export function onEdge({ line, isClosed }: Outline, count: number): Spot[] {
  const ways = line.slice(isClosed ? 0 : 1).map((end, i): [Spot, Spot, number] => {
    const [from, to] = isClosed ? [end, line[(i + 1) % line.length]] : [line[i], end];
    return [from, to, Math.hypot(to[0] - from[0], to[1] - from[1])];
  });
  const long = ways.reduce((sum, [, , way]) => sum + way, 0);
  const step = isClosed ? long / count : long / Math.max(count - 1, 1);
  const start = !isClosed && count === 1 ? long / 2 : 0;
  let [at, passed] = [0, 0];
  return Array.from({ length: count }, (_, i): Spot => {
    const wanted = start + i * step;
    while (at < ways.length - 1 && passed + ways[at][2] < wanted) passed += ways[at++][2];
    const [from, to, way] = ways[at];
    const share = way ? clamp((wanted - passed) / way, 0, 1) : 0;
    return [from[0] + (to[0] - from[0]) * share, from[1] + (to[1] - from[1]) * share];
  });
}

/** Tells whether a point is inside of a closed line. */
export function isInside(line: Spot[], [x, y]: Spot): boolean {
  let isIn = false;
  line.forEach(([ax, ay], i) => {
    const [bx, by] = line[(i + 1) % line.length];
    if (ay > y !== by > y && x < ((bx - ax) * (y - ay)) / (by - ay) + ax) isIn = !isIn;
  });
  return isIn;
}

/** Returns the area inside of a closed line. */
const areaOf = (line: Spot[]): number =>
  Math.abs(
    line.reduce((sum, [ax, ay], i) => {
      const [bx, by] = line[(i + 1) % line.length];
      return sum + (ax * by - bx * ay) / 2;
    }, 0),
  );

/** Returns the points of a grid of triangles inside of a closed line. The grid is moved by some shares of its steps. */
function grid(line: Spot[], gap: number, [right, up]: Spot): Spot[] {
  const high = gap * Math.sqrt(0.75);
  const [low, top] = endsOf(line, 1);
  const [first, last] = endsOf(line, 0);
  const rows = Math.ceil((top - low) / high / 2) + 1;
  const columns = Math.ceil((last - first) / gap / 2) + 1;
  const [x, y] = [(first + last) / 2 + right * gap, (low + top) / 2 + up * high];
  const spots: Spot[] = [];
  for (let row = rows; row >= -rows; row--) {
    const shift = row % 2 ? 0.5 : 0;
    for (let column = -columns; column <= columns; column++) {
      const spot: Spot = [x + (column + shift) * gap, y + row * high];
      if (isInside(line, spot)) spots.push(spot);
    }
  }
  return spots;
}

/** Fills a closed line evenly with as many points as possible that are not far from the wanted count. */
export function filled(line: Spot[], count: number): Spot[] {
  const usual = Math.sqrt(areaOf(line) / count / Math.sqrt(0.75));
  if (!usual) return onEdge({ line, isClosed: true }, count);
  let best: Spot[] = [];
  for (let i = 0; i < TRIES; i++) {
    const way = (i % 2 ? 1 : -1) * Math.ceil(i / 2);
    for (const shift of SHIFTS) {
      const spots = grid(line, usual * (1 + way / TRIES), shift);
      const isBetter = Math.abs(spots.length - count) < Math.abs(best.length - count);
      if (spots.length && (isBetter || !best.length)) best = spots;
    }
    if (best.length === count) break;
  }
  return best.length ? best : onEdge({ line, isClosed: true }, 1);
}

/** Returns where the points of a shape can be. Nobody follows a filled one. */
export function spreadsOf({ kind, use }: Pick<Figure, 'kind' | 'use'>): Spread[] {
  const spreads = FIGURES.find((it) => it.kind === kind)?.spreads ?? ['edge'];
  return use === 'path' ? spreads.filter((spread) => spread !== 'filled') : spreads;
}

/** Returns the points of a shape in centimetres around its middle, to the right and up. */
export function spotsOf(figure: Omit<Figure, 'middle' | 'turn'>): Spot[] {
  const outline = outlineOf(figure);
  const spreads = spreadsOf(figure);
  const spread = spreads.includes(figure.spread) ? figure.spread : spreads[0];
  const isPath = figure.use === 'path';
  const least = isPath && outline.isClosed ? FEWEST_TURNS : isPath ? 2 : LIMITS.count[0];
  const count = clamp(Math.round(figure.count), least, LIMITS.count[1]);
  if (spread === 'corners') return outline.line;
  const spots = spread === 'filled' ? filled(outline.line, count) : onEdge(outline, count);
  return isPath ? roundTrip(spots, outline.isClosed) : spots;
}

/** Rounds a length to a hundredth. */
const rounded = (value: number): number => Math.round(value * 100) / 100;

/** Returns where points around the middle of a shape are in the map. */
export function placedAt({ middle, turn }: Pick<Figure, 'middle' | 'turn'>, spots: Spot[]): Vec3[] {
  const [, right, up] = axesOf(turn);
  return spots.map(([x, y]) => each(plus(plus(middle, right, x), up, y), rounded));
}

/** Returns the change that puts the points of a shape into the map. */
export function changeOf(figure: Figure): Change {
  const places = placedAt(figure, spotsOf(figure));
  return figure.use === 'path'
    ? { do: 'path', bot: figure.bot, points: places, speed: figure.speed }
    : { do: 'spawns', places, is_only: figure.isOnly };
}

/** Returns the flat box around a shape, so that the mouse can hold it like something in the map. */
export const itemOf = (figure: Figure, id: string): Item => ({
  id,
  kind: 'mark',
  name: nameOf(figure),
  middle: figure.middle,
  size: [0, figure.width, figure.kind === 'line' ? 0 : figure.height],
  turn: figure.turn,
  axes: axesOf(figure.turn),
  can_size: true,
  is_hidden: false,
  can_hide: false,
  change: null,
  mesh: null,
});

/** Names a shape. */
export const nameOf = ({ kind }: Pick<Figure, 'kind'>): string =>
  FIGURES.find((it) => it.kind === kind)?.name ?? '';

/** Returns the corners with which somebody begins a shape of one's own: those of the shape before, if it has a few. */
export function ownOf(figure: Pick<Figure, 'kind' | 'corners' | 'own'>): Spot[] {
  if (figure.kind === 'own') return figure.own;
  const hasCorners = ['polygon', 'box', 'star'].includes(figure.kind);
  const from = hasCorners ? figure : { ...figure, kind: 'polygon' as const, corners: 8 };
  const { line } = outlineOf({
    ...from,
    use: 'spawns',
    spread: 'corners',
    count: 1,
    width: 1,
    height: 1,
    isOnly: false,
    bot: '',
    speed: 0,
  });
  return line.slice(0, LIMITS.own[1]);
}

/** Returns how far a bot must stay away from everything. */
export const reachOf = (scene: Scene | null | undefined): number =>
  ROOM +
  Math.max(0, ...(scene?.bots ?? []).map(({ radius, height }) => Math.max(radius, height / 2)));

/** Lists the bots that can get a path. In Aimbeast, a change names the file of the original, not the one of the copy. */
export function leadable(
  sheet: Sheet | null,
  scene: Scene | null | undefined,
  isKovaaks: boolean,
): string[] {
  if (!isKovaaks) {
    const groups = sheet?.groups ?? [];
    return groups.filter(({ kind }) => kind === 'bot').map(({ name }) => name);
  }
  const bots = scene?.bots.filter((bot) => !bot.is_helper) ?? [];
  return [...new Set(bots.map(({ name }) => name))];
}
