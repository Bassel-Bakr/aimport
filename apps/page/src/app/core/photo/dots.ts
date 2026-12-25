// Puts dots of other tints before the triangles of a photo, where a smooth area is between two tints (docs/builder.md, "Photos").

import type { Picture, Shades } from './light';

/** How dots are placed. */
export interface Dotting {
  /** Whether they are as bright as what is around them and lie evenly. Otherwise each one makes up for those before it. */
  isEven: boolean;
  /** Cells from one dot to the next. */
  size: number;
  /** What it costs that a dot is brighter or darker than what is behind it, if they do not lie evenly. */
  calm: number;
}

/** Dots of one size. */
export interface Dots {
  /** Cells from one dot to the next. */
  size: number;
  /** The column, the row, the tint and the level of light of each dot. */
  all: [number, number, number, number][];
}

/** Where a dot can be, and what it would look like. */
interface Field {
  /** Dots in a row. */
  width: number;
  /** Count of rows. */
  height: number;
  /** Red, green and blue of the picture at each place. */
  aim: Float32Array;
  /** The same of the triangles. */
  back: Float32Array;
}

const TILE = 64;
const REACH = 9;
const SOFT = 1.9;
const BRIGHTS = 256;
const SAME = 0.03;
const MOST_SHARE = 0.6;
const GRAIN = 0.03;
const DARKEST = 0.03;
const LEAST = 1e-5;
const MOST_PRICE = 0.5;
const HALVINGS = 9;
const STEP = 4;
const LEFT = 0.35;
const EDGE = 30;
const PASSES: [number, number, number][] = [
  [1, 0, 7 / 16],
  [-1, 1, 3 / 16],
  [0, 1, 5 / 16],
  [1, 1, 1 / 16],
];

/** Returns the order in which the places of a square get dots, so that any number of the first ones lies evenly. */
function orderOf(): Float32Array {
  const count = TILE * TILE;
  const order = new Float32Array(count);
  const force = Float64Array.from({ length: count }, (_, i) => ((i * 0.618_034) % 1) / 1e3);
  const ways: [number, number, number][] = [];
  for (let y = -REACH; y <= REACH; y++) {
    for (let x = -REACH; x <= REACH; x++) {
      ways.push([x, y, Math.exp(-(x * x + y * y) / (2 * SOFT ** 2))]);
    }
  }
  for (let n = 0; n < count; n++) {
    let next = 0;
    for (let i = 1; i < count; i++) if (force[i] < force[next]) next = i;
    order[next] = (n + 0.5) / count;
    const [column, row] = [next % TILE, Math.floor(next / TILE)];
    for (const [x, y, push] of ways) {
      force[((row + y + TILE) % TILE) * TILE + ((column + x + TILE) % TILE)] += push;
    }
    force[next] = Infinity;
  }
  return order;
}

/** The order of the places, once it is known. */
let order: Float32Array | null = null;

/** Returns the light that a colour has for the eye, as a square root. */
const brightness = (r: number, g: number, b: number): number =>
  Math.sqrt(Math.max(0, 0.2126 * r + 0.7152 * g + 0.0722 * b));

/** Finds the largest number of dots that is not too large, by the price that each one has to be worth. */
function priced(most: number, count: (price: number) => number): number {
  if (count(LEAST) <= most) return LEAST;
  let [low, high] = [LEAST, MOST_PRICE];
  for (let i = 0; i < HALVINGS; i++) {
    const middle = Math.sqrt(low * high);
    if (count(middle) > most) low = middle;
    else high = middle;
  }
  return high;
}

/** Places dots. */
export class Dotter {
  /** Knows the picture, its triangles as amounts of light, and the tints. */
  constructor(
    private readonly picture: Picture,
    private readonly base: Float32Array,
    private readonly shades: Shades,
  ) {}

  /** Places at most so many dots. */
  place({ isEven, size, calm }: Dotting, most: number): Dots {
    const all = isEven ? this.even(size, most) : this.spread(size, calm, most);
    return { size, all };
  }

  /** Reads the picture and the triangles around each place, up to so many cells beyond it. */
  private field(size: number, beyond: number): Field {
    const { width, height, light } = this.picture;
    const [columns, rows] = [Math.floor(width / size), Math.floor(height / size)];
    const aim = new Float32Array(columns * rows * 3);
    const back = new Float32Array(columns * rows * 3);
    const span = (at: number, end: number): [number, number] => [
      Math.max(0, Math.floor((at - beyond) * size)),
      Math.min(end, Math.floor((at + 1 + beyond) * size)),
    ];
    for (let i = 0; i < columns * rows; i++) {
      const [left, right] = span(i % columns, width);
      const [top, bottom] = span(Math.floor(i / columns), height);
      const share = 1 / ((right - left) * (bottom - top));
      for (let y = top; y < bottom; y++) {
        for (let at = (y * width + left) * 3; at < (y * width + right) * 3; at++) {
          const c = (at - y * width * 3) % 3;
          aim[i * 3 + c] += light[at] * share;
          back[i * 3 + c] += this.base[at] * share;
        }
      }
    }
    return { width: columns, height: rows, aim, back };
  }

  /** Returns how calm the picture is around each place, from 0 in details to 1. */
  private calmness({ width, height, aim }: Field, reach: number): Float32Array {
    const looks = Float32Array.from({ length: width * height }, (_, i) =>
      brightness(aim[i * 3], aim[i * 3 + 1], aim[i * 3 + 2]),
    );
    return looks.map((_, i) => {
      const [x, y] = [i % width, Math.floor(i / width)];
      let [low, high] = [1, 0];
      for (let v = Math.max(0, y - reach); v <= Math.min(height - 1, y + reach); v++) {
        for (let u = Math.max(0, x - reach); u <= Math.min(width - 1, x + reach); u++) {
          low = Math.min(low, looks[v * width + u]);
          high = Math.max(high, looks[v * width + u]);
        }
      }
      return 1 / (1 + EDGE * (high - low));
    });
  }

  /** Returns for each tint and brightness the level of light that looks as bright, or a negative number. */
  private levels(): Int16Array {
    const { shades } = this;
    const found = new Int16Array(shades.tints.length * BRIGHTS).fill(-1);
    const look = (tint: number, level: number): number => {
      const [r, g, b] = shades.light.subarray(shades.at(tint, level), shades.at(tint, level) + 3);
      return brightness(r, g, b);
    };
    return found.map((_, i) => {
      const tint = Math.floor(i / BRIGHTS);
      const wanted = (i % BRIGHTS) / (BRIGHTS - 1);
      let best = 0;
      for (let level = 1; level < shades.levels; level++) {
        if (Math.abs(look(tint, level) - wanted) < Math.abs(look(tint, best) - wanted)) {
          best = level;
        }
      }
      return Math.abs(look(tint, best) - wanted) < SAME ? best : -1;
    });
  }

  /** Places dots evenly that are as bright as what is behind them. */
  private even(size: number, most: number): Dots['all'] {
    order ??= orderOf();
    const ranks = order;
    const field = this.field(size, 0.5);
    const { width, back } = field;
    const [calm, levels] = [this.calmness(field, 1), this.levels()];
    const shown = calm.map((_, i) => brightness(back[i * 3], back[i * 3 + 1], back[i * 3 + 2]));
    const mixes = Array.from(calm, (own, i) => {
      const bright = Math.min(BRIGHTS - 1, Math.round(shown[i] * (BRIGHTS - 1)));
      const mix = this.mixAt(field, i, (tint) => levels[tint * BRIGHTS + bright]);
      return { ...mix, gain: mix.share ? (own * mix.gain) / mix.share : 0 };
    });
    const isThere = (i: number, price: number): boolean => {
      const rank = ranks[(Math.floor(i / width) % TILE) * TILE + ((i % width) % TILE)];
      return mixes[i].gain > price && mixes[i].share > rank;
    };
    const count = (price: number): number =>
      mixes.reduce((sum, _, i) => sum + Number(isThere(i, price)), 0);
    const price = priced(most, count);
    return mixes.flatMap(({ tint, level }, i): Dots['all'] =>
      isThere(i, price) ? [[i % width, Math.floor(i / width), tint, level]] : [],
    );
  }

  /** Finds the tint that brings a place closest if a share of it gets dots, and how much closer that is. */
  private mixAt(
    { aim, back }: Field,
    place: number,
    levelOf: (tint: number) => number,
  ): { tint: number; level: number; share: number; gain: number } {
    const { shades } = this;
    const at = place * 3;
    const far = (share: number, own: number): number => {
      let sum = 0;
      for (let c = 0; c < 3; c++) {
        const mixed = back[at + c] + share * (shades.light[own + c] - back[at + c]);
        sum += (Math.sqrt(Math.max(0, mixed)) - Math.sqrt(aim[at + c])) ** 2;
      }
      return sum;
    };
    const none = far(0, 0);
    const best = { tint: 0, level: 0, share: 0, gain: 0 };
    for (let tint = 0; tint < shades.tints.length; tint++) {
      const level = levelOf(tint);
      if (level < 0) continue;
      const own = shades.at(tint, level);
      let [along, long, apart] = [0, 0, 0];
      for (let c = 0; c < 3; c++) {
        const weight = 1 / (DARKEST + aim[at + c]);
        const way = shades.light[own + c] - back[at + c];
        along += weight * way * (aim[at + c] - back[at + c]);
        long += weight * way * way;
        apart += (shades.roots[own + c] - Math.sqrt(back[at + c])) ** 2;
      }
      if (long < 1e-6 || along <= 0) continue;
      const share = Math.min(MOST_SHARE, along / long);
      const gain = none - far(share, own) - GRAIN * share * (1 - share) * apart;
      if (gain > best.gain) Object.assign(best, { tint, level, share, gain });
    }
    return best;
  }

  /** Places dots one after the other, each time the best one. What is still off goes to the places beside it. */
  private spread(size: number, calm: number, most: number): Dots['all'] {
    const field = this.field(size, 0);
    const calmness = this.calmness(field, 2);
    const price = priced(most, (it) => this.pass(field, calmness, calm, it).length);
    return this.pass(field, calmness, calm, price);
  }

  /** Goes over all places once. */
  private pass(field: Field, calmness: Float32Array, calm: number, price: number): Dots['all'] {
    const { width, height, aim, back } = field;
    const { light, levels } = this.shades;
    const left = new Float32Array(aim.length);
    const all: Dots['all'] = [];
    const wanted: [number, number, number] = [0, 0, 0];
    for (let y = 0; y < height; y++) {
      const way = y % 2 ? -1 : 1;
      for (let i = 0; i < width; i++) {
        const x = way > 0 ? i : width - 1 - i;
        const place = y * width + x;
        for (let c = 0; c < 3; c++) {
          wanted[c] = Math.max(0, aim[place * 3 + c] + left[place * 3 + c]);
        }
        const dot = this.dotAt(field, place, wanted, calm, price / Math.max(0.02, calmness[place]));
        if (dot >= 0) {
          all.push([x, y, Math.floor(dot / 3 / levels), (dot / 3) % levels]);
        }
        const share = Math.min(1, calmness[place] * 1.6);
        for (let c = 0; c < 3; c++) {
          const shown = dot >= 0 ? light[dot + c] : back[place * 3 + c];
          const off = Math.min(LEFT, Math.max(-LEFT, wanted[c] - shown)) * share;
          for (const [right, down, part] of PASSES) {
            const [u, v] = [x + right * way, y + down];
            if (u >= 0 && u < width && v < height) left[(v * width + u) * 3 + c] += off * part;
          }
        }
      }
    }
    return all;
  }

  /** Returns where the look of the best dot for a place is, or a negative number if none is worth its price. */
  private dotAt(
    { back }: Field,
    place: number,
    wanted: [number, number, number],
    calm: number,
    price: number,
  ): number {
    const { roots } = this.shades;
    const [r, g, b] = wanted.map(Math.sqrt);
    const at = place * 3;
    const own = [Math.sqrt(back[at]), Math.sqrt(back[at + 1]), Math.sqrt(back[at + 2])];
    const behind = (own[0] + own[1] + own[2]) / 3;
    let least = (own[0] - r) ** 2 + (own[1] - g) ** 2 + (own[2] - b) ** 2 - price;
    let best = -1;
    if (least <= 0) return best;
    for (let i = 0; i < roots.length; i += 3 * STEP) {
      const bright = (roots[i] + roots[i + 1] + roots[i + 2]) / 3;
      const off =
        (roots[i] - r) ** 2 +
        (roots[i + 1] - g) ** 2 +
        (roots[i + 2] - b) ** 2 +
        calm * (bright - behind) ** 2;
      if (off < least) [least, best] = [off, i];
    }
    return best;
  }
}
