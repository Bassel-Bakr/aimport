// Finds the thing with the largest number while the numbers change (docs/builder.md, "Photos").

/** Things that are sorted by their numbers as far as needed. */
export class Queue {
  /** The things, each before the two that are behind it. */
  private readonly all: Int32Array;
  /** Where each thing is, or a negative number. */
  private readonly places: Int32Array;
  /** Count of the things. */
  private count = 0;

  /** Knows the numbers of all things, and has some of them from the beginning. */
  constructor(
    private readonly numbers: Float64Array,
    some: number,
  ) {
    this.all = new Int32Array(numbers.length);
    this.places = new Int32Array(numbers.length).fill(-1);
    for (let thing = 0; thing < some; thing++) this.put(thing);
  }

  /** Returns the thing with the largest number. */
  first(): number {
    return this.all[0];
  }

  /** Puts a thing where it belongs, after its number has changed or if it is new. */
  put(thing: number): void {
    if (this.places[thing] < 0) this.set(this.count++, thing);
    this.rise(thing);
    this.sink(thing);
  }

  /** Puts a thing at a place. */
  private set(place: number, thing: number): void {
    this.all[place] = thing;
    this.places[thing] = place;
  }

  /** Lets a thing pass those before it that have smaller numbers. */
  private rise(thing: number): void {
    const { all, numbers } = this;
    let place = this.places[thing];
    while (place > 0) {
      const before = (place - 1) >> 1;
      if (numbers[all[before]] >= numbers[thing]) break;
      this.set(place, all[before]);
      place = before;
    }
    this.set(place, thing);
  }

  /** Lets those behind a thing pass it that have larger numbers. */
  private sink(thing: number): void {
    const { all, numbers } = this;
    let place = this.places[thing];
    for (;;) {
      const [left, right] = [place * 2 + 1, place * 2 + 2];
      if (left >= this.count) break;
      const isRight = right < this.count && numbers[all[right]] > numbers[all[left]];
      const next = isRight ? right : left;
      if (numbers[all[next]] <= numbers[thing]) break;
      this.set(place, all[next]);
      place = next;
    }
    this.set(place, thing);
  }
}
