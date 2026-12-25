// A genetic search that goes on until somebody stops it (docs/builder.md, "Photos" and "Text labels").

import { Dice, choose } from './dice';

/** What lives, and how far it is off. */
export interface Living {
  /** How far it is off, where less is better. */
  cost: number;
}

/** What a genetic search needs to know about its versions. */
export interface Nature<V extends Living> {
  /** How many new versions are made at the same time. */
  count: number;
  /** Makes the first version. */
  first: () => Promise<V>;
  /** Makes a new version from one or two others. */
  change: (one: V, other: V | null, seed: number) => Promise<V>;
  /** Shows a version, and returns the score of the best one so far. */
  show: (best: V, isThorough: boolean) => Promise<number>;
}

const SIZE = 6;
const MIXING = 0.6;
const PAUSE = 4000;
const LITTLE = 0.004;
const PATIENCE = 6;
const LOOK = 100;

/** Returns how far a version is off. */
const costOf = (one: Living): number => one.cost;

/** Lets versions live, mix and die. */
export class Life<V extends Living> {
  /** The versions that live now. */
  private readonly living: V[] = [];
  /** What picks at random. */
  private readonly dice = new Dice(5);
  /** The first version, once there is one. */
  private first: V | null = null;
  /** Whether the search goes on. */
  private isOn = false;

  /** Knows how versions are made. */
  constructor(private readonly nature: Nature<V>) {}

  /** Goes on until somebody stops it or the versions hardly get better. */
  async go(): Promise<void> {
    if (this.isOn) return;
    this.isOn = true;
    const { nature } = this;
    this.first ??= await nature.first();
    const { first } = this;
    await Promise.all([
      this.watch(Infinity),
      ...Array.from({ length: nature.count }, () => this.live(first)),
    ]);
    await this.show(true);
  }

  /** Ends the search after the versions that are being made now. */
  stop(): void {
    this.isOn = false;
  }

  /** Makes one new version after the other. */
  private async live(first: V): Promise<void> {
    if (!this.isOn) return;
    const { living, dice } = this;
    const isMixing = living.length > 2 && dice.next() < MIXING;
    const one = living.length ? choose(living, costOf, dice) : first;
    const other = isMixing ? dice.pick(living.filter((it) => it !== one)) : null;
    this.welcome(await this.nature.change(one, other, dice.below(1e9)));
    await this.live(first);
  }

  /** Lets a new version live, and the worst one die if there are too many. */
  private welcome(child: V): void {
    const { living } = this;
    living.push(child);
    if (living.length <= Math.max(SIZE, this.nature.count)) return;
    const worst = living.reduce((a, b) => (b.cost > a.cost ? b : a));
    living.splice(living.indexOf(worst), 1);
  }

  /** Shows the best version now and then, and ends the search if it has hardly become better for a while. */
  private async watch(before: number, idle = 0): Promise<void> {
    await this.wait(PAUSE);
    if (!this.isOn) return;
    const score = await this.show(false);
    const isBetter = score < before * (1 - LITTLE);
    if (!isBetter && idle + 1 >= PATIENCE) this.stop();
    else await this.watch(Math.min(before, score), isBetter ? 0 : idle + 1);
  }

  /** Shows the best version, and returns the best score so far. */
  private async show(isThorough: boolean): Promise<number> {
    const { living } = this;
    if (!living.length) return Infinity;
    return this.nature.show(
      living.reduce((a, b) => (b.cost < a.cost ? b : a)),
      isThorough,
    );
  }

  /** Waits for so many milliseconds, or until the search is stopped. */
  private async wait(time: number): Promise<void> {
    if (time <= 0 || !this.isOn) return;
    await new Promise((resolve) => setTimeout(resolve, LOOK));
    await this.wait(time - LOOK);
  }
}
