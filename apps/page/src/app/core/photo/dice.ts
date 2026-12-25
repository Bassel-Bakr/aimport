// Numbers that look random, but are the same each time (docs/builder.md, "Photos").

/** Throws numbers. */
export class Dice {
  /** Knows where to begin. */
  constructor(private seed: number) {
    for (let i = 0; i < 9; i++) this.next();
  }

  /** Returns a number from 0 to almost 1. */
  next(): number {
    this.seed = (Math.imul(this.seed, 1_664_525) + 1_013_904_223) | 0;
    return (this.seed >>> 0) / 4_294_967_296;
  }

  /** Returns a whole number that is smaller than a count. */
  below(count: number): number {
    return Math.floor(this.next() * count);
  }

  /** Returns one of some things. */
  pick<T>(all: T[]): T {
    return all[this.below(all.length)];
  }
}

/** Returns the best of three things that are picked, so that good ones get picked more often. */
export function choose<T>(all: T[], cost: (one: T) => number, dice: Dice): T {
  const some = [dice.pick(all), dice.pick(all), dice.pick(all)];
  return some.reduce((best, one) => (cost(one) < cost(best) ? one : best));
}
