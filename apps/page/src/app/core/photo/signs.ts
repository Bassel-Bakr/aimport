// Makes a picture out of a number of text labels: large ones for even areas, small ones for details (docs/builder.md, "Text
// labels").

import type { Dice } from './dice';
import { type Rgb, type Picture, nameOf } from './light';
import { Queue } from './queue';

/** A label. Its signs are bars that fill cells of its level, every third one of a row and every second row. */
export interface Sign {
  /** Its level. The cells of each one are twice as large as those of the one before. */
  level: number;
  /** The column of its first cell. */
  left: number;
  /** The row of its first cell. */
  top: number;
  /** The numbers of its bars, row by row. */
  bars: number[];
  /** The square roots of its red, green and blue as amounts of light. */
  colour: Rgb;
}

/** Labels that live in a genetic search. */
export interface Version {
  /** The labels, those at the back first. */
  signs: Sign[];
  /** How far the picture is off. */
  cost: number;
}

/** A label as a text. */
export interface Written {
  /** Its colour, as red, green and blue with two hexadecimal digits each. */
  colour: string;
  /** Its text. */
  text: string;
  /** Its middle in cells of the picture, to the right and down. */
  middle: [number, number];
  /** How many cells of the picture one of its cells is wide and high. */
  size: [number, number];
  /** How many others are behind it. */
  layer: number;
}

/** Cells of one size, and what is known about each. */
interface Level {
  /** How many cells of the picture one is wide and high. */
  size: [number, number];
  /** Cells in a row. */
  width: number;
  /** Count of rows. */
  height: number;
  /** For each cell the first column of the picture that its bar fills, and the one behind the last. */
  columns: Int32Array;
  /** The same for rows. */
  rows: Int32Array;
  /** For each column of the picture the first cell whose bar fills it, and the last one. */
  overColumns: Int32Array;
  /** The same for rows. */
  overRows: Int32Array;
  /** For each cell the count of its places with a colour, the sums of these, and the sum of their squares. */
  sums: Float64Array;
  /** For each cell the count of its places without a colour. */
  empty: Float64Array;
  /** For each cell how far it is off now. */
  off: Float64Array;
}

/** Cells that can become a label. */
interface Block {
  /** Their level. */
  level: number;
  /** The column of the first one. */
  left: number;
  /** The row of the first one. */
  top: number;
}

/** The columns of a label. */
export const COLUMNS = 20;
/** The rows of a label. */
export const ROWS = 20;
/** Cells from one bar to the next in a row. */
export const ACROSS = 3;
/** Rows from one line to the next. */
export const DOWN = 2;
/** The width of a bar in cells. */
export const WIDE = 1.2;
/** The height of a bar in cells. */
export const HIGH = 1.38;

const NUMBERS = 5;
const MISSING = 1.5;
const EXTRA = 3;
const WORTH = 0.004;
const SEEDS = 5;
const ROUNDS = 3;
const FEWEST = 8;
const EDGE = 2;
const LEAST_LOST = 0.05;
const MORE_LOST = 0.3;

/** Returns the first place whose middle a bar fills, and the one behind the last. */
const filled = (cell: number, size: number, share: number): [number, number] => [
  Math.ceil(cell * size - 0.5),
  Math.floor((cell + share) * size - 0.5) + 1,
];

/** Returns the count of cells of about a size, and the exact size with which their bars end where the picture does. */
const fitted = (end: number, size: number, share: number): [number, number] => {
  const count = Math.max(1, Math.round(end / size - share + 1));
  return [count, end / (count - 1 + share)];
};

/** Places labels one after the other, each time the one that brings the picture closest. */
export class Signer {
  /** The labels, those at the back first. */
  readonly signs: Sign[] = [];
  /** How far the picture is off. */
  total = 0;
  /** What is seen at each place. */
  readonly shown: Float32Array;

  /** The sizes of cells. */
  private readonly levels: Level[] = [];
  /** What can become a label. */
  private readonly blocks: Block[] = [];
  /** The number of the first block of each level. */
  private readonly firsts: number[] = [];
  /** How far each place is off. */
  private readonly off: Float32Array;
  /** How far it was off before the last label there. */
  private readonly before: Float32Array;
  /** The number of the last label at each place, or a negative number. */
  readonly owners: Int32Array;
  /** How much each block is worth. */
  private readonly worth: Float64Array;
  /** Whether that is only the most that it can be. */
  private readonly isOld: Uint8Array;
  /** The blocks that can be worth more than before since the last label. */
  private readonly risen = new Set<number>();
  /** The best blocks. */
  private queue: Queue;

  /** Knows the picture, and which of its places have a colour. */
  constructor(
    readonly picture: Picture,
    private readonly isThere: Uint8Array,
  ) {
    const { width, height } = picture;
    this.shown = new Float32Array(width * height * 3);
    this.off = new Float32Array(width * height);
    this.before = new Float32Array(width * height);
    this.owners = new Int32Array(width * height);
    for (let size = 1; size * FEWEST <= Math.max(width, height); size *= 2) {
      this.levels.push(this.levelOf(size));
    }
    this.levels.forEach((level, i) => this.divide(level, i));
    this.worth = new Float64Array(this.blocks.length);
    this.isOld = new Uint8Array(this.blocks.length);
    this.queue = new Queue(this.worth, 0);
    this.clear();
  }

  /** Works out what is in the cells of a size. */
  private levelOf(size: number): Level {
    const { width: wide, height: high, roots } = this.picture;
    const [[width, across], [height, down]] = [fitted(wide, size, WIDE), fitted(high, size, HIGH)];
    const [columns, overColumns] = spans(width, across, WIDE, wide);
    const [rows, overRows] = spans(height, down, HIGH, high);
    const sums = new Float64Array(width * height * NUMBERS);
    const empty = new Float64Array(width * height);
    for (let cell = 0; cell < width * height; cell++) {
      const [x, y] = [cell % width, Math.floor(cell / width)];
      let count = 0;
      for (let v = rows[y * 2]; v < rows[y * 2 + 1]; v++) {
        for (let u = columns[x * 2]; u < columns[x * 2 + 1]; u++) {
          const at = v * wide + u;
          if (!this.isThere[at]) continue;
          count++;
          for (let c = 0; c < 3; c++) {
            const root = roots[at * 3 + c];
            sums[cell * NUMBERS + 1 + c] += root;
            sums[cell * NUMBERS + 4] += root * root;
          }
        }
      }
      sums[cell * NUMBERS] = count;
      const all = (columns[x * 2 + 1] - columns[x * 2]) * (rows[y * 2 + 1] - rows[y * 2]);
      empty[cell] = all - count;
    }
    const off = new Float64Array(width * height);
    const all = { width, height, columns, rows, overColumns, overRows, sums, empty, off };
    return { size: [across, down], ...all };
  }

  /** Divides the cells of a level into blocks. */
  private divide({ width, height }: Level, level: number): void {
    this.firsts.push(this.blocks.length);
    for (let top = 0; top < height; top += ROWS * DOWN) {
      for (let left = 0; left < width; left += COLUMNS * ACROSS) {
        for (let part = 0; part < ACROSS * DOWN; part++) {
          const own = { level, left: left + (part % ACROSS), top: top + Math.floor(part / ACROSS) };
          this.blocks.push(own);
        }
      }
    }
  }

  /** Takes all labels away. */
  clear(): void {
    const { isThere, off, levels } = this;
    this.signs.length = 0;
    this.shown.fill(0);
    this.owners.fill(-1);
    this.total = 0;
    for (let at = 0; at < off.length; at++) {
      off[at] = isThere[at] ? MISSING : 0;
      this.total += off[at];
    }
    this.before.set(off);
    for (const level of levels) {
      for (let cell = 0; cell < level.off.length; cell++) {
        level.off[cell] = level.sums[cell * NUMBERS] * MISSING;
      }
    }
  }

  /** Returns how much closer the picture gets if a cell has a bar of a colour. */
  private gain({ sums, empty, off }: Level, cell: number, [r, g, b]: Rgb): number {
    const at = cell * NUMBERS;
    const product = r * sums[at + 1] + g * sums[at + 2] + b * sums[at + 3];
    const then = sums[at] * (r * r + g * g + b * b) - 2 * product + sums[at + 4];
    return off[cell] - then - empty[cell] * EXTRA;
  }

  /** Lists the cells of a block that have something in them. */
  private cellsOf({ level, left, top }: Block): number[] {
    const { width, height, sums } = this.levels[level];
    const cells: number[] = [];
    for (let row = 0; row < ROWS; row++) {
      const y = top + row * DOWN;
      if (y >= height) break;
      for (let column = 0; column < COLUMNS; column++) {
        const x = left + column * ACROSS;
        if (x < width && sums[(y * width + x) * NUMBERS]) cells.push(y * width + x);
      }
    }
    return cells;
  }

  /** Returns the mean colour of the cells that get closer with a colour, and how much closer they get. */
  private better(level: Level, cells: number[], colour: Rgb): { colour: Rgb; gain: number } {
    const { sums } = level;
    let [count, r, g, b, gain] = [0, 0, 0, 0, 0];
    for (const cell of cells) {
      const own = this.gain(level, cell, colour) - WORTH;
      if (own <= 0) continue;
      gain += own;
      const at = cell * NUMBERS;
      count += sums[at];
      r += sums[at + 1];
      g += sums[at + 2];
      b += sums[at + 3];
    }
    return { colour: count ? [r / count, g / count, b / count] : colour, gain };
  }

  /** Finds the best colour for a block, and how much closer the picture gets with it. */
  private best(block: Block): { colour: Rgb; gain: number } {
    const level = this.levels[block.level];
    const cells = this.cellsOf(block);
    let best: { colour: Rgb; gain: number } = { colour: [0, 0, 0], gain: 0 };
    if (!cells.length) return best;
    const { off, sums } = level;
    const worst = cells.reduce((a, b) => (off[b] > off[a] ? b : a));
    for (let seed = 0; seed < SEEDS; seed++) {
      const cell = seed ? cells[Math.floor(((seed - 0.5) / (SEEDS - 1)) * cells.length)] : worst;
      const at = cell * NUMBERS;
      let colour = [1, 2, 3].map((c) => sums[at + c] / sums[at]) as Rgb;
      let gain = 0;
      for (let round = 0; round < ROUNDS; round++) {
        const next = this.better(level, cells, colour);
        if (next.gain > best.gain) best = { colour, gain: next.gain };
        if (next.gain <= gain) break;
        [colour, gain] = [next.colour, next.gain];
      }
    }
    return best;
  }

  /** Looks again how much a block is worth. */
  private weigh(block: number): void {
    this.worth[block] = this.best(this.blocks[block]).gain;
    this.isOld[block] = 0;
    this.queue.put(block);
  }

  /** Paints the bars of a label that bring the picture closer, and returns the label. */
  private paint({ level: at, left, top }: Block, colour: Rgb, some: Iterable<number>): Sign {
    const level = this.levels[at];
    const { width, columns, rows } = level;
    const number = this.signs.length;
    const bars: number[] = [];
    for (const cell of some) {
      if (this.gain(level, cell, colour) <= WORTH) continue;
      const [x, y] = [cell % width, Math.floor(cell / width)];
      bars.push(((y - top) / DOWN) * COLUMNS + (x - left) / ACROSS);
      for (let v = rows[y * 2]; v < rows[y * 2 + 1]; v++) {
        for (let u = columns[x * 2]; u < columns[x * 2 + 1]; u++) this.fill(u, v, colour, number);
      }
    }
    const sign = { level: at, left, top, bars, colour };
    this.signs.push(sign);
    return sign;
  }

  /** Gives a place the colour of a label. */
  private fill(x: number, y: number, colour: Rgb, number: number): void {
    const { picture, off, shown } = this;
    const at = y * picture.width + x;
    let then = EXTRA;
    if (this.isThere[at]) {
      then = 0;
      for (let c = 0; c < 3; c++) then += (colour[c] - picture.roots[at * 3 + c]) ** 2;
    }
    shown.set(colour, at * 3);
    this.owners[at] = number;
    this.before[at] = off[at];
    const change = then - off[at];
    off[at] = then;
    this.total += change;
    for (let i = 0; i < this.levels.length; i++) {
      const { overColumns, overRows, width, off: all } = this.levels[i];
      for (let v = overRows[y * 2]; v <= overRows[y * 2 + 1]; v++) {
        for (let u = overColumns[x * 2]; u <= overColumns[x * 2 + 1]; u++) {
          all[v * width + u] += change;
          if (change > 0) this.raise(this.blockAt(i, u, v), change);
        }
      }
    }
  }

  /** Returns the number of the block with a cell. */
  private blockAt(level: number, x: number, y: number): number {
    const [wide, high] = [COLUMNS * ACROSS, ROWS * DOWN];
    const across = Math.ceil(this.levels[level].width / wide);
    const place = Math.floor(y / high) * across + Math.floor(x / wide);
    return this.firsts[level] + (place * DOWN + (y % DOWN)) * ACROSS + (x % ACROSS);
  }

  /** Remembers that a block can be worth so much more. */
  private raise(block: number, by: number): void {
    this.worth[block] += by;
    this.risen.add(block);
  }

  /** Has the blocks that a new label touches looked at again when it is their turn. */
  private touch({ level: at, left, top }: Block): void {
    const { size } = this.levels[at];
    const [wide, high] = [COLUMNS * ACROSS, ROWS * DOWN];
    this.levels.forEach((level, i) => {
      const [by, down] = [0, 1].map((axis) => size[axis] / level.size[axis]);
      const across = Math.ceil(level.width / wide);
      const rows = Math.ceil(level.height / high);
      const [x, y] = [
        Math.floor((left * by - EDGE) / wide),
        Math.floor((top * down - EDGE) / high),
      ];
      const [u, v] = [((left + wide) * by) / wide, ((top + high) * down) / high];
      for (let row = Math.max(0, y); row <= Math.min(rows - 1, v); row++) {
        for (let column = Math.max(0, x); column <= Math.min(across - 1, u); column++) {
          const first = this.firsts[i] + (row * across + column) * ACROSS * DOWN;
          this.isOld.fill(1, first, first + ACROSS * DOWN);
        }
      }
    });
    for (const block of this.risen) this.queue.put(block);
    this.risen.clear();
  }

  /** Adds labels until there are so many, or none makes the picture better. */
  grow(most: number): void {
    this.queue = new Queue(this.worth, 0);
    this.blocks.forEach((_, i) => this.weigh(i));
    this.risen.clear();
    while (this.signs.length < most) {
      const next = this.queue.first();
      if (this.worth[next] <= 0) return;
      if (this.isOld[next]) {
        this.weigh(next);
        continue;
      }
      const block = this.blocks[next];
      const { colour } = this.best(block);
      this.paint(block, colour, this.cellsOf(block));
      this.weigh(next);
      this.touch(block);
    }
  }

  /** Places labels without a search. */
  place(most: number): void {
    this.clear();
    this.grow(most);
    this.load(this.review().signs);
    this.grow(most);
  }

  /** Gives each label the mean colour of what is still seen of it, and returns how much each one is worth. */
  private review(): { signs: Sign[]; worth: Float64Array } {
    const { signs, owners, off, before, picture } = this;
    const sums = new Float64Array(signs.length * 4);
    const worth = new Float64Array(signs.length);
    for (let at = 0; at < owners.length; at++) {
      const own = owners[at];
      if (own < 0) continue;
      worth[own] += before[at] - off[at];
      if (!this.isThere[at]) continue;
      sums[own * 4 + 3]++;
      for (let c = 0; c < 3; c++) sums[own * 4 + c] += picture.roots[at * 3 + c];
    }
    const painted = signs.map((sign, i) => {
      const [r, g, b, count] = sums.subarray(i * 4, i * 4 + 4);
      return count ? { ...sign, colour: [r / count, g / count, b / count] as Rgb } : sign;
    });
    return { signs: painted, worth };
  }

  /** Places labels from before, those at the back first. */
  load(signs: Sign[]): void {
    this.clear();
    for (const sign of signs) {
      const { width } = this.levels[sign.level];
      const cells = sign.bars.map(
        (bar) =>
          (sign.top + Math.floor(bar / COLUMNS) * DOWN) * width +
          sign.left +
          (bar % COLUMNS) * ACROSS,
      );
      if (!this.paint(sign, sign.colour, cells).bars.length) this.signs.pop();
    }
  }

  /** Takes labels away that matter little and places others, as long as that helps and there is time. */
  improve(most: number, time: number, dice: Dice): void {
    const from = performance.now();
    this.grow(most);
    let best = this.version();
    while (performance.now() - from < time) {
      const { signs, worth } = this.review();
      const share = LEAST_LOST + MORE_LOST * dice.next() ** 2;
      const luck = worth.map((value) => value * (0.5 + dice.next()));
      const limit = luck.toSorted()[Math.floor(share * luck.length)] ?? 0;
      this.load(signs.filter((_, i) => luck[i] > limit));
      this.grow(most);
      if (this.total < best.cost) best = this.version();
      else this.load(best.signs);
    }
    this.load(best.signs);
  }

  /** Makes a new version from one or two others. */
  breed({ signs }: Version, other: Version | null, time: number, most: number, dice: Dice): void {
    this.load(other ? this.mixed(signs, other.signs, dice) : signs);
    this.improve(most, time, dice);
  }

  /** Returns the labels as they are now. */
  version(): Version {
    return { signs: [...this.signs], cost: this.total };
  }

  /** Takes the labels on one side of a line from one list, and those on the other side from another one. */
  private mixed(one: Sign[], other: Sign[], dice: Dice): Sign[] {
    const { width, height } = this.picture;
    const angle = dice.next() * Math.PI * 2;
    const [x, y] = [dice.next() * width, dice.next() * height];
    const isAhead = ({ level, left, top }: Sign): boolean => {
      const { size } = this.levels[level];
      const across = (left + (COLUMNS * ACROSS) / 2) * size[0] - x;
      const down = (top + (ROWS * DOWN) / 2) * size[1] - y;
      return across * Math.cos(angle) + down * Math.sin(angle) > 0;
    };
    const ranked = (signs: Sign[]): { sign: Sign; rank: number }[] =>
      signs.map((sign, i) => ({ sign, rank: i / signs.length }));
    return [
      ...ranked(one).filter(({ sign }) => isAhead(sign)),
      ...ranked(other).filter(({ sign }) => !isAhead(sign)),
    ]
      .toSorted((a, b) => a.rank - b.rank)
      .map(({ sign }) => sign);
  }

  /** Returns how much light is seen at each place. Where nothing has to be, it is as in the picture if nothing is there. */
  light(): Float32Array {
    const { shown, owners, isThere, picture } = this;
    return shown.map((root, i) => {
      const at = Math.floor(i / 3);
      return owners[at] < 0 && !isThere[at] ? picture.light[i] : root * root;
    });
  }

  /** Writes all labels. Each one is before those that it covers. */
  write(): Written[] {
    const { width, height } = this.picture;
    const layers = new Int32Array(width * height);
    return this.signs.map((sign) => {
      const { size } = this.levels[sign.level];
      const [columns, rows] = [sign.bars.map((it) => it % COLUMNS), sign.bars.map(rowOf)];
      const places = sign.bars.map((_, i): [number, number, number, number] => {
        const x = (sign.left + columns[i] * ACROSS) * size[0];
        const y = (sign.top + rows[i] * DOWN) * size[1];
        return [
          Math.floor(x),
          Math.min(width, Math.ceil(x + WIDE * size[0])),
          Math.floor(y),
          Math.min(height, Math.ceil(y + HIGH * size[1])),
        ];
      });
      let layer = 0;
      for (const [left, right, top, bottom] of places) {
        for (let y = top; y < bottom; y++) {
          for (let x = left; x < right; x++) layer = Math.max(layer, layers[y * width + x]);
        }
      }
      for (const [left, right, top, bottom] of places) {
        for (let y = top; y < bottom; y++)
          layers.fill(layer + 1, y * width + left, y * width + right);
      }
      return { ...textOf(sign, columns, rows, size), layer };
    });
  }
}

/** Returns the row of a bar. */
const rowOf = (bar: number): number => Math.floor(bar / COLUMNS);

/** Writes the bars of a label as a text without empty lines and columns around it. */
function textOf(
  { left, top, colour }: Sign,
  columns: number[],
  rows: number[],
  size: [number, number],
): Omit<Written, 'layer'> {
  const [low, high] = [Math.min(...columns), Math.max(...columns)];
  const [first, last] = [Math.min(...rows), Math.max(...rows)];
  const lines = Array.from({ length: last - first + 1 }, () =>
    Array.from({ length: high - low + 1 }, () => ' '),
  );
  columns.forEach((column, i) => (lines[rows[i] - first][column - low] = '|'));
  return {
    colour: nameOf(colour.map((root) => root * root) as Rgb),
    text: lines.map((line) => line.join('')).join('\n'),
    middle: [
      (left + ((low + high) / 2) * ACROSS + WIDE / 2) * size[0],
      (top + ((first + last) / 2) * DOWN + HIGH / 2) * size[1],
    ],
    size,
  };
}

/** Returns which places the bars of all cells of a row or a column fill, and which cells fill each place. */
function spans(count: number, size: number, share: number, end: number): [Int32Array, Int32Array] {
  const places = new Int32Array(count * 2);
  const over = new Int32Array(end * 2);
  for (let i = 0; i < end; i++) over.set([count, -1], i * 2);
  for (let cell = 0; cell < count; cell++) {
    const [from, to] = filled(cell, size, share);
    const [first, last] = [Math.max(0, from), Math.min(end, to)];
    places.set([first, last], cell * 2);
    for (let i = first; i < last; i++) {
      over[i * 2] = Math.min(over[i * 2], cell);
      over[i * 2 + 1] = cell;
    }
  }
  return [places, over];
}
