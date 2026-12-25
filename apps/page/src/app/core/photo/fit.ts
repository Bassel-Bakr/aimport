// Finds the tint and the light of a triangle that come closest to a picture (docs/builder.md, "Photos").

import type { Picture, Shades } from './light';

const CUBE = 32;
const FEW = 4;
const THIN = 1e-4;

/** Finds the cells of a triangle row by row. */
export class Rows {
  /** The first cell of the row. */
  low = 0;
  /** The cell behind the last one of the row. */
  high = 0;

  /** Finds the cells whose middle is in a triangle. */
  find(row: number, x: ArrayLike<number>, y: ArrayLike<number>): void {
    const middle = row + 0.5;
    let [low, high] = [Infinity, -Infinity];
    for (let i = 0; i < 3; i++) {
      const j = i === 2 ? 0 : i + 1;
      if (y[i] <= middle === y[j] <= middle) continue;
      const at = x[i] + ((middle - y[i]) * (x[j] - x[i])) / (y[j] - y[i]);
      if (at < low) low = at;
      if (at > high) high = at;
    }
    this.low = low > high ? 0 : Math.ceil(low - 0.5);
    this.high = low > high ? 0 : Math.ceil(high - 0.5);
  }
}

/** Fits triangles to a picture. */
export class Fitter {
  /** The best tint of the last triangle. */
  tint = 0;
  /** The level of light at its corners. */
  readonly levels = new Float64Array(3);
  /** The cell that is furthest off, to the right and down. */
  readonly worst = new Int32Array(2);
  /** What each tint costs in addition. */
  readonly bias: Float64Array;

  /** The best level of each tint for each colour. */
  private readonly best: Float32Array;
  /** Where the best levels of each cell are. */
  private readonly keys: Int32Array;
  /** For each tint the sums of its best levels, alone and times both ways through the triangle. */
  private readonly sums: Float64Array;
  /** For each tint the level at the first corner, and how much more it is at both others. */
  private readonly planes: Float64Array;
  /** For each tint how far it is off. */
  private readonly off: Float64Array;
  /** For each tint how far its worst cell is off, and which one that is. */
  private readonly peaks: Float64Array;
  /** The corners of the triangle. */
  private readonly x = new Float64Array(3);
  /** The corners of the triangle. */
  private readonly y = new Float64Array(3);
  /** The rows of the triangle. */
  private readonly rows = new Rows();

  /** Knows the picture and the tints. */
  constructor(
    readonly picture: Picture,
    readonly shades: Shades,
  ) {
    const count = shades.tints.length;
    this.bias = new Float64Array(count);
    this.sums = new Float64Array(count * 3);
    this.planes = new Float64Array(count * 3);
    this.off = new Float64Array(count);
    this.peaks = new Float64Array(count * 2);
    this.best = this.levelsOf();
    const { roots } = picture;
    const step = (at: number): number => Math.min(CUBE - 1, Math.floor(roots[at] * CUBE));
    this.keys = Int32Array.from({ length: roots.length / 3 }, (_, cell) => {
      const at = cell * 3;
      return ((step(at) * CUBE + step(at + 1)) * CUBE + step(at + 2)) * count;
    });
  }

  /** Finds the best level of each tint for all colours. */
  private levelsOf(): Float32Array {
    const { shades } = this;
    const best = new Float32Array(CUBE ** 3 * shades.tints.length);
    for (let i = 0; i < best.length; i++) {
      const tint = i % shades.tints.length;
      const colour = Math.floor(i / shades.tints.length);
      const parts = [Math.floor(colour / CUBE / CUBE), Math.floor(colour / CUBE) % CUBE];
      const [r, g, b] = [...parts, colour % CUBE].map((part) => (part + 0.5) / CUBE);
      let least = Infinity;
      for (let level = 0; level < shades.levels; level += 2) {
        const at = shades.at(tint, level);
        const far =
          (shades.roots[at] - r) ** 2 +
          (shades.roots[at + 1] - g) ** 2 +
          (shades.roots[at + 2] - b) ** 2;
        if (far < least) [least, best[i]] = [far, level];
      }
    }
    return best;
  }

  /** Finds the best tint and light for a triangle whose points are clockwise, and returns how far it is off. */
  fit(ax: number, ay: number, bx: number, by: number, cx: number, cy: number): number {
    const { x, y } = this;
    x[0] = ax;
    x[1] = bx;
    x[2] = cx;
    y[0] = ay;
    y[1] = by;
    y[2] = cy;
    const size = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
    if (size <= 0) return 0;
    if (!this.collect(size)) return this.guess();
    return this.compare(size);
  }

  /** Works out the plane of light of each tint that is closest to the best levels of all cells, if there are any. */
  private collect(size: number): boolean {
    const { x, y, rows, sums, best, keys } = this;
    const { width } = this.picture;
    const count = this.bias.length;
    sums.fill(0);
    let [cells, su, sv, suu, suv, svv] = [0, 0, 0, 0, 0, 0];
    const end = Math.max(y[0], y[1], y[2]);
    for (let row = Math.min(y[0], y[1], y[2]); row < end; row++) {
      rows.find(row, x, y);
      const down = row + 0.5 - y[0];
      for (let cell = rows.low; cell < rows.high; cell++) {
        const right = cell + 0.5 - x[0];
        const u = (right * (y[2] - y[0]) - down * (x[2] - x[0])) / size;
        const v = ((x[1] - x[0]) * down - (y[1] - y[0]) * right) / size;
        cells++;
        su += u;
        sv += v;
        suu += u * u;
        suv += u * v;
        svv += v * v;
        const key = keys[row * width + cell];
        for (let tint = 0; tint < count; tint++) {
          const level = best[key + tint];
          sums[tint * 3] += level;
          sums[tint * 3 + 1] += level * u;
          sums[tint * 3 + 2] += level * v;
        }
      }
    }
    if (cells) this.solve(cells, su, sv, suu - (su * su) / cells, suv - (su * sv) / cells, svv);
    return cells > 0;
  }

  /** Solves the planes from the sums over all cells. */
  private solve(cells: number, su: number, sv: number, uu: number, uv: number, svv: number): void {
    const { sums, planes } = this;
    const vv = svv - (sv * sv) / cells;
    const size = uu * vv - uv * uv;
    const isFlat = cells < FEW || size < THIN * cells;
    const last = this.shades.levels - 1;
    const within = (level: number): number => Math.min(last, Math.max(0, level));
    for (let at = 0; at < sums.length; at += 3) {
      const middle = sums[at] / cells;
      const [zu, zv] = [sums[at + 1] - middle * su, sums[at + 2] - middle * sv];
      const right = isFlat ? 0 : (zu * vv - zv * uv) / size;
      const down = isFlat ? 0 : (zv * uu - zu * uv) / size;
      const first = middle - (right * su + down * sv) / cells;
      planes[at] = within(first);
      planes[at + 1] = within(first + right) - planes[at];
      planes[at + 2] = within(first + down) - planes[at];
    }
  }

  /** Compares the planes of all tints with the picture, and takes the best one. */
  private compare(size: number): number {
    const { x, y, rows, planes, off, peaks, shades } = this;
    const { width, roots } = this.picture;
    const look = shades.roots;
    const count = off.length;
    off.fill(0);
    peaks.fill(-1);
    const end = Math.max(y[0], y[1], y[2]);
    for (let row = Math.min(y[0], y[1], y[2]); row < end; row++) {
      rows.find(row, x, y);
      const down = row + 0.5 - y[0];
      for (let cell = rows.low; cell < rows.high; cell++) {
        const right = cell + 0.5 - x[0];
        const u = (right * (y[2] - y[0]) - down * (x[2] - x[0])) / size;
        const v = ((x[1] - x[0]) * down - (y[1] - y[0]) * right) / size;
        const at = (row * width + cell) * 3;
        for (let tint = 0; tint < count; tint++) {
          const plane = tint * 3;
          const level = (planes[plane] + planes[plane + 1] * u + planes[plane + 2] * v + 0.5) | 0;
          const own = (tint * shades.levels + level) * 3;
          const r = look[own] - roots[at];
          const g = look[own + 1] - roots[at + 1];
          const b = look[own + 2] - roots[at + 2];
          const far = r * r + g * g + b * b;
          off[tint] += far;
          if (far > peaks[tint * 2]) {
            peaks[tint * 2] = far;
            peaks[tint * 2 + 1] = row * width + cell;
          }
        }
      }
    }
    return this.take();
  }

  /** Takes the tint that is the least off. */
  private take(): number {
    const { off, bias, planes, levels, peaks, worst } = this;
    let best = 0;
    for (let tint = 1; tint < off.length; tint++) {
      if (off[tint] + bias[tint] < off[best] + bias[best]) best = tint;
    }
    this.tint = best;
    levels[0] = planes[best * 3];
    levels[1] = levels[0] + planes[best * 3 + 1];
    levels[2] = levels[0] + planes[best * 3 + 2];
    worst[0] = peaks[best * 2 + 1] % this.picture.width;
    worst[1] = Math.floor(peaks[best * 2 + 1] / this.picture.width);
    return off[best];
  }

  /** Takes the colour at the middle of a triangle that is too thin for the middle of any cell. */
  private guess(): number {
    const { x, y, shades, bias, worst } = this;
    const { width, height, roots } = this.picture;
    worst[0] = Math.min(width - 1, Math.floor((x[0] + x[1] + x[2]) / 3));
    worst[1] = Math.min(height - 1, Math.floor((y[0] + y[1] + y[2]) / 3));
    const cell = worst[1] * width + worst[0];
    let least = Infinity;
    for (let tint = 0; tint < bias.length; tint++) {
      const level = this.best[this.keys[cell] + tint];
      const at = shades.at(tint, level);
      let far = bias[tint];
      for (let c = 0; c < 3; c++) far += (shades.roots[at + c] - roots[cell * 3 + c]) ** 2;
      if (far >= least) continue;
      least = far;
      this.tint = tint;
      this.levels.fill(level);
    }
    return 0;
  }
}
