// Finds the tints for a photo, by a genetic search or without one (docs/builder.md, "Photos").

import type { Light } from '../data';
import { type Dice, choose } from './dice';
import { LOWEST, type Picture, type Rgb, seen } from './light';

/** A colour of the picture. */
interface Sample {
  /** The colour. */
  colour: Rgb;
  /** The square roots of it. */
  roots: Rgb;
  /** Which share of the picture has it. That of smooth areas counts more. */
  share: number;
}

/** Some tints and how far the picture is off with them. */
interface Palette {
  /** The tints. */
  tints: Rgb[];
  /** What each of them can look like. */
  looks: Float64Array[];
  /** How far the picture is off. */
  cost: number;
}

const BINS = 20;
const MOST_SAMPLES = 500;
const EDGE = 12;
const DEGREES = 4;
const NUMBERS = 6;
const PER_DOT = 4e-4;
const DARKEST = 0.03;
const HALF = 0.5;
const LEAST = 0.002;
const SIZE = 20;
const FRESH = 0.05;
const CANDIDATES = 120;

/** Returns how different a cell is from its neighbours. */
function edgeAt({ width, roots }: Picture, cell: number): number {
  const ways = [3, width * 3];
  return ways.reduce(
    (sum, way) =>
      [0, 1, 2].reduce(
        (all, c) => all + Math.abs(roots[cell * 3 + c + way] - roots[cell * 3 + c - way]),
        sum,
      ),
    0,
  );
}

/** Returns the most frequent colours of a picture. */
function samplesOf(picture: Picture): Sample[] {
  const { width, height, light, roots } = picture;
  const bins = new Map<number, [number, number, number, number]>();
  for (let y = 1; y < height - 1; y += 2) {
    for (let x = 1; x < width - 1; x += 2) {
      const cell = y * width + x;
      const weight = 1 / (1 + EDGE * edgeAt(picture, cell));
      const [r, g, b] = [0, 1, 2].map((c) =>
        Math.min(BINS - 1, Math.floor(roots[cell * 3 + c] * BINS)),
      );
      const key = (r * BINS + g) * BINS + b;
      const sum = bins.get(key) ?? [0, 0, 0, 0];
      bins.set(key, sum);
      for (let c = 0; c < 3; c++) sum[c] += weight * light[cell * 3 + c];
      sum[3] += weight;
    }
  }
  const most = [...bins.values()].toSorted((a, b) => b[3] - a[3]).slice(0, MOST_SAMPLES);
  const total = most.reduce((sum, bin) => sum + bin[3], 0);
  return most.map(([r, g, b, weight]) => {
    const colour: Rgb = [r / weight, g / weight, b / weight];
    return { colour, roots: colour.map(Math.sqrt) as Rgb, share: weight / total };
  });
}

/** Makes a tint of a colour, so that the brightest light shows about this one. */
const tintOf = (colour: Rgb): Rgb => {
  const most = Math.max(...colour, 0.05);
  return colour.map((value) => Math.max(LEAST, value / most)) as Rgb;
};

/** Returns how different two tints look. */
const apart = (a: Rgb, b: Rgb): number =>
  a.reduce((sum, value, c) => sum + (Math.sqrt(value) - Math.sqrt(b[c])) ** 2, 0);

/** Returns how far the picture is off with some tints. */
const cost = (one: Palette): number => one.cost;

/** Knows how close some tints come to a picture. */
export class Palettes {
  /** The colours of the picture. */
  private readonly samples: Sample[];
  /** The nearest look of each tint. */
  private readonly near = new Float64Array(NUMBERS * 8);

  /** Reads a picture. A dot costs so much for how different it looks. */
  constructor(
    picture: Picture,
    private readonly light: Light,
    private readonly grain: number,
  ) {
    this.samples = samplesOf(picture);
  }

  /** Returns everything that a tint can look like. */
  private looks(tint: Rgb): Float64Array {
    const { step, shades } = this.light;
    const count = Math.floor(((shades.length - 1) * step - LOWEST) / DEGREES) + 1;
    const all = Array.from({ length: count }, (_, i) => {
      const look = seen(this.light, tint, LOWEST + i * DEGREES);
      return [...look, ...look.map(Math.sqrt)];
    });
    return Float64Array.from(all.flat());
  }

  /** Finds the nearest look of a tint, and returns how far that is off. */
  private nearest(looks: Float64Array, [r, g, b]: Rgb, tint: number): number {
    let [least, at] = [Infinity, 0];
    for (let i = 0; i < looks.length; i += NUMBERS) {
      const far = (looks[i + 3] - r) ** 2 + (looks[i + 4] - g) ** 2 + (looks[i + 5] - b) ** 2;
      if (far < least) [least, at] = [far, i];
    }
    for (let i = 0; i < NUMBERS; i++) this.near[tint * NUMBERS + i] = looks[at + i];
    return least;
  }

  /** Returns how far a colour is off if the best share of a second tint is mixed into the first one. */
  private mixed({ colour, roots }: Sample, first: number, second: number): number {
    const { near } = this;
    const [a, b] = [first * NUMBERS, second * NUMBERS];
    let [along, long, unlike] = [0, 0, 0];
    for (let c = 0; c < 3; c++) {
      const weight = 1 / (DARKEST + colour[c]);
      const way = near[b + c] - near[a + c];
      along += weight * way * (colour[c] - near[a + c]);
      long += weight * way * way;
      unlike += (near[b + 3 + c] - near[a + 3 + c]) ** 2;
    }
    if (long < 1e-9 || along <= 0) return Infinity;
    const share = Math.min(HALF, along / long);
    let off = this.grain * share * (1 - share) * unlike + PER_DOT * share;
    for (let c = 0; c < 3; c++) {
      off += (Math.sqrt(near[a + c] + share * (near[b + c] - near[a + c])) - roots[c]) ** 2;
    }
    return off;
  }

  /** Returns how far the whole picture is off with some tints. */
  private cost(looks: Float64Array[]): number {
    let sum = 0;
    for (const sample of this.samples) {
      let [best, first] = [Infinity, 0];
      for (let i = 0; i < looks.length; i++) {
        const off = this.nearest(looks[i], sample.roots, i);
        if (off < best) [best, first] = [off, i];
      }
      for (let i = 0; i < looks.length; i++) {
        if (i !== first) best = Math.min(best, this.mixed(sample, first, i));
      }
      sum += sample.share * best;
    }
    return sum;
  }

  /** Puts tints together. */
  private made(tints: Rgb[], looks = tints.map((tint) => this.looks(tint))): Palette {
    return { tints, looks, cost: this.cost(looks) };
  }

  /** Chooses one tint after the other, each time the one that helps most. */
  first(count: number): Rgb[] {
    const step = Math.max(1, Math.floor(this.samples.length / CANDIDATES));
    const some = this.samples.filter((_, i) => i % step === 0);
    const all = some.map(({ colour }) => tintOf(colour)).concat([[1, 1, 1]]);
    let best = this.made([]);
    while (best.tints.length < count && all.length) {
      const { tints, looks } = best;
      const next = all.map((tint) => this.made([...tints, tint], [...looks, this.looks(tint)]));
      best = next.reduce((a, b) => (b.cost < a.cost ? b : a));
    }
    return best.tints;
  }

  /** Returns some tints with one of them changed at random, less and less. */
  private changed({ tints, looks }: Palette, heat: number, dice: Dice): Palette {
    const at = dice.below(tints.length);
    const isNew = dice.next() < FRESH;
    const vary = (value: number): number =>
      dice.next() < 0.6 ? value * Math.exp((dice.next() - HALF) * (0.05 + 0.6 * heat)) : value;
    const tint = isNew ? tintOf(dice.pick(this.samples).colour) : (tints[at].map(vary) as Rgb);
    const within = tint.map((value) => Math.min(1, Math.max(LEAST, value))) as Rgb;
    return this.made(tints.with(at, within), looks.with(at, this.looks(within)));
  }

  /** Mixes two palettes: each tint comes from one of both, where alike ones are partners. */
  private crossed(one: Palette, other: Palette, dice: Dice): Palette {
    const left = other.tints.map((_, i) => i);
    const picks = one.tints.map((tint, i): [Rgb, Float64Array] => {
      const far = left.map((j) => apart(tint, other.tints[j]));
      const [partner] = left.splice(far.indexOf(Math.min(...far)), 1);
      return dice.next() < HALF
        ? [tint, one.looks[i]]
        : [other.tints[partner], other.looks[partner]];
    });
    return this.made(
      picks.map(([tint]) => tint),
      picks.map(([, looks]) => looks),
    );
  }

  /** Improves tints by a genetic search for so many milliseconds. */
  evolve(first: Rgb[], time: number, dice: Dice): Rgb[] {
    const from = performance.now();
    const past = (): number => (performance.now() - from) / time;
    const all = [this.made(first)];
    while (all.length < SIZE) all.push(this.changed(dice.pick(all), 1, dice));
    while (past() < 1) {
      const parent = choose(all, cost, dice);
      const mixed =
        dice.next() < HALF ? this.crossed(parent, choose(all, cost, dice), dice) : parent;
      const child = this.changed(mixed, Math.max(0, 1 - past()), dice);
      const worst = all.reduce((at, one, i) => (one.cost > all[at].cost ? i : at), 0);
      const isKnown = all.some((one) => Math.abs(one.cost - child.cost) < 1e-9);
      if (child.cost < all[worst].cost && !isKnown) all[worst] = child;
    }
    return all.reduce((a, b) => (b.cost < a.cost ? b : a)).tints;
  }
}
