// Finds the best photo for a number of vertices with several workers (docs/builder.md, "Photos").

import type { Light } from '../data';
import type { Raster } from '../shape';
import type { Dotting } from './dots';
import { Life } from './life';
import type { Rgb } from './light';
import type { Version } from './painter';
import type { Finished, Results, Task } from './work';

/** Has a worker do something. */
export type Ask = <T extends Task>(task: T) => Promise<Results[T['do']]>;

/** What somebody wants. */
export interface Wish {
  /** The picture. */
  raster: Raster;
  /** The light of the game. */
  light: Light;
  /** The largest number of tints. */
  tints: number;
  /** The largest number of vertices. */
  vertices: number;
}

/** What was found so far. */
export interface Found extends Finished {
  /** Whether the genetic search has found it. */
  isEvolved: boolean;
}

/** A way to share the vertices between triangles and dots. */
interface Split {
  /** Which part of the vertices triangles get. */
  share: number;
  /** What it costs that a dot looks different from what is around it. */
  grain: number;
  /** The kinds of dots that are tried first. */
  ways: Dotting[];
  /** Those that are tried at the end. */
  more: Dotting[];
}

/** Dots that lie evenly. */
const even = (size: number): Dotting => ({ isEven: true, size, calm: 0 });

/** Dots that make up for each other. */
const spread = (size: number, calm: number): Dotting => ({ isEven: false, size, calm });

const SOFT = {
  grain: 0.2,
  ways: [even(2.5), spread(2.5, 0.3)],
  more: [even(2), even(3.5), spread(2, 0.3), spread(3.5, 0.3)],
};
const STRONG = {
  grain: 0.01,
  ways: [spread(2.5, 0.1), spread(3.5, 0.1)],
  more: [spread(1.5, 0.1), spread(2, 0.1), spread(3, 0.1), spread(4, 0.1)],
};
const SPLITS: Split[] = [
  { share: 1, ...SOFT },
  { share: 0.75, ...SOFT },
  { share: 0.45, ...SOFT },
  { share: 0.06, ...STRONG },
];
const FEWEST = 6;
const TINT_TIME = 1500;
const LONGEST_SLICE = 2500;
const SLICE_PER_CELL = 1 / 400;

/** Some workers, each of which does one thing at a time. */
export class Crew {
  /** Those who have nothing to do. */
  private readonly idle: Ask[];
  /** What waits for one of them. */
  private readonly waiting: ((ask: Ask) => void)[] = [];

  /** Knows all workers. */
  constructor(readonly all: Ask[]) {
    this.idle = [...all];
  }

  /** Has the next free worker do something, before everything else that waits if it is urgent. */
  async ask<T extends Task>(task: T, isUrgent = false): Promise<Results[T['do']]> {
    const own =
      this.idle.pop() ??
      (await new Promise<Ask>((resolve) =>
        isUrgent ? this.waiting.unshift(resolve) : this.waiting.push(resolve),
      ));
    try {
      return await own(task);
    } finally {
      const next = this.waiting.shift();
      if (next) next(own);
      else this.idle.push(own);
    }
  }
}

/** A photo and what it was made of. */
interface Made extends Finished {
  /** How the vertices are shared. */
  split: Split;
  /** Its tints. */
  tints: Rgb[];
  /** Its triangles. */
  version: Version;
}

/** Returns how many vertices the triangles of a split get. */
const forTriangles = ({ vertices }: Wish, { share }: Split): number =>
  Math.max(FEWEST, Math.floor(vertices * share));

/** Makes a photo without a search. */
async function plain(crew: Crew, wish: Wish, split: Split): Promise<Made> {
  const { grain, ways } = split;
  const tints = await crew.ask({ do: 'tints', count: wish.tints, grain, time: 0, seed: 1 });
  const most = forTriangles(wish, split);
  const version = await crew.ask({ do: 'first', tints, most });
  const parts = await crew.ask({ do: 'parts', tints, most, one: version });
  const { vertices } = wish;
  const { photo, look } = await crew.ask({ do: 'finish', tints, parts, vertices, ways });
  return { photo, look, split, tints, version };
}

/** Looks for the best version of a picture. */
export interface Seeker {
  /** Makes a first version. */
  start: () => Promise<void>;
  /** Improves it until somebody stops that or it hardly gets better. */
  enhance: () => Promise<void>;
  /** Stops improving it. */
  stop: () => void;
}

/** Looks for the best photo of a picture. */
export class Search implements Seeker {
  /** The workers. */
  private readonly crew: Crew;
  /** The best photo without the genetic search, once it is there. */
  private made: Made | null = null;
  /** The best photo so far. */
  private best: Found | null = null;
  /** The tints of the genetic search. */
  private tints: Rgb[] = [];
  /** The genetic search, once somebody wants it. */
  private life: Life<Version> | null = null;

  /** Knows the workers, what somebody wants and who hears about each better photo. */
  constructor(
    private readonly asks: Ask[],
    private readonly wish: Wish,
    private readonly tell: (found: Found) => void,
  ) {
    this.crew = new Crew(asks);
  }

  /** Makes a photo without the genetic search. */
  async start(): Promise<void> {
    const { raster, light } = this.wish;
    await Promise.all(this.asks.map((ask) => ask({ do: 'open', raster, light })));
    const all = await Promise.all(SPLITS.map((split) => plain(this.crew, this.wish, split)));
    this.made = all.reduce((a, b) => (b.look.score < a.look.score ? b : a));
    this.show(this.made, false);
    this.show(await this.finish(this.made, true), false);
  }

  /** Lets versions live, mix and die until somebody stops it or it hardly gets better. */
  async enhance(): Promise<void> {
    if (!this.made) return;
    this.life ??= this.begin(this.made);
    await this.life.go();
  }

  /** Ends the genetic search after what the workers do now. */
  stop(): void {
    this.life?.stop();
  }

  /** Returns a genetic search that begins with a photo. */
  private begin(made: Made): Life<Version> {
    const { crew, wish } = this;
    const { grain } = made.split;
    const { width, height } = wish.raster;
    const time = Math.min(LONGEST_SLICE, width * height * SLICE_PER_CELL);
    const most = forTriangles(wish, made.split);
    return new Life<Version>({
      count: crew.all.length,
      first: async () => {
        const wanted = { do: 'tints', count: wish.tints, grain, time: TINT_TIME, seed: 7 } as const;
        this.tints = await crew.ask(wanted);
        return made.version;
      },
      change: (one, other, seed) => {
        const own = { tints: this.tints, most, one, time, seed };
        return other
          ? crew.ask({ do: 'cross', other, ...own })
          : crew.ask({ do: 'polish', ...own });
      },
      show: async (version, isThorough) => {
        const { split } = made;
        this.show(await this.finish({ split, tints: this.tints, version }, isThorough), true);
        return this.best?.look.score ?? Infinity;
      },
    });
  }

  /** Tells about a photo if it is the best one. */
  private show({ photo, look }: Finished, isEvolved: boolean): void {
    if (this.best && look.score >= this.best.look.score) return;
    this.best = { photo, look, isEvolved };
    this.tell(this.best);
  }

  /** Puts dots on a version, and returns the best photo. */
  private async finish(
    { split, tints, version }: Pick<Made, 'split' | 'tints' | 'version'>,
    isThorough: boolean,
  ): Promise<Finished> {
    const { crew, wish } = this;
    const { vertices } = wish;
    const most = forTriangles(wish, split);
    const parts = await crew.ask({ do: 'parts', tints, most, one: version }, true);
    const ways = isThorough && split.share < 1 ? [...split.ways, ...split.more] : split.ways;
    const all = await Promise.all(
      ways.map((way) => crew.ask({ do: 'finish', tints, parts, vertices, ways: [way] }, true)),
    );
    return all.reduce((a, b) => (b.look.score < a.look.score ? b : a));
  }
}
