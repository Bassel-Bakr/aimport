// Finds the best picture for a number of text labels with several workers (docs/builder.md, "Text labels").

import type { Raster } from '../shape';
import { Life } from './life';
import type { Look } from './photo';
import { type Ask, Crew, type Seeker } from './search';
import type { Version, Written } from './signs';

/** What somebody wants. */
export interface Order {
  /** The picture. Its transparent cells get no labels. */
  raster: Raster;
  /** The largest number of labels. */
  labels: number;
}

/** A picture of text labels. */
export interface Mosaic {
  /** Its labels. */
  labels: Written[];
  /** Its cells in a row. */
  width: number;
  /** How it looks. */
  look: Look;
  /** Whether the genetic search has found it. */
  isEvolved: boolean;
}

const SLICE = 2500;

/** Looks for the best labels of a picture. */
export class Mosaics implements Seeker {
  /** The workers. */
  private readonly crew: Crew;
  /** The labels without the genetic search, once they are there. */
  private made: Version | null = null;
  /** The best score so far. */
  private score = Infinity;
  /** The genetic search. */
  private readonly life: Life<Version>;

  /** Knows the workers, what somebody wants and who hears about each better picture. */
  constructor(
    private readonly asks: Ask[],
    private readonly order: Order,
    private readonly tell: (found: Mosaic) => void,
  ) {
    const { labels: most } = order;
    this.crew = new Crew(asks);
    this.life = new Life<Version>({
      count: asks.length,
      first: () => this.first(),
      change: (one, other, seed) =>
        this.crew.ask({ do: 'breed', most, one, other, time: SLICE, seed }),
      show: (version) => this.show(version, true),
    });
  }

  /** Places labels without a genetic search. */
  async start(): Promise<void> {
    const { raster } = this.order;
    await Promise.all(this.asks.map((ask) => ask({ do: 'open', raster, light: null })));
    await this.show(await this.first(), false);
  }

  /** Improves the labels until somebody stops that or they hardly get better. */
  enhance(): Promise<void> {
    return this.life.go();
  }

  /** Stops improving them. */
  stop(): void {
    this.life.stop();
  }

  /** Returns the labels without a genetic search. */
  private async first(): Promise<Version> {
    this.made ??= await this.crew.ask({ do: 'place', most: this.order.labels });
    return this.made;
  }

  /** Tells about labels if they are the best ones, and returns the best score so far. */
  private async show(one: Version, isEvolved: boolean): Promise<number> {
    const { labels, look } = await this.crew.ask({ do: 'write', one }, true);
    if (look.score < this.score) {
      this.score = look.score;
      this.tell({ labels, look, width: this.order.raster.width, isEvolved });
    }
    return this.score;
  }
}
