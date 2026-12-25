// What the light of the game makes of a tint (docs/builder.md, "Photos").

import type { Light } from '../data';
import type { Raster } from '../shape';

/** Red, green and blue as amounts of light from 0 to 1. */
export type Rgb = [number, number, number];

/** A picture whose colours are amounts of light. */
export interface Picture {
  /** Cells in a row. */
  width: number;
  /** Count of rows. */
  height: number;
  /** Red, green and blue of all cells. */
  light: Float32Array;
  /** The square roots of them, whose differences are about as large as they look. */
  roots: Float32Array;
}

/** The angle in degrees below which the light gets no darker. */
export const LOWEST = 40;
/** Levels of light in a degree. */
export const FINE = 2;

const OPAQUE = 255;
const BEND = 0.04045;
const SLOPE = 12.92;

/** Returns how much light a part of a colour from 0 to 255 stands for. */
export const linear = (value: number): number =>
  value / 255 <= BEND ? value / 255 / SLOPE : ((value / 255 + 0.055) / 1.055) ** 2.4;

/** Returns the part of a colour from 0 to 255 that stands for so much light. */
export const written = (light: number): number =>
  255 * (light <= BEND / SLOPE ? light * SLOPE : 1.055 * light ** (1 / 2.4) - 0.055);

/** Returns a tint as red, green and blue with two hexadecimal digits each. */
export const nameOf = (tint: Rgb): string =>
  tint.map((value) => Math.round(written(value)).toString(16).padStart(2, '0')).join('');

/** Reads a picture. What is transparent shows white behind it. */
export function pictureFrom({ width, height, pixels }: Raster): Picture {
  const light = new Float32Array(width * height * 3);
  const known = Float32Array.from({ length: 256 }, (_, value) => linear(value));
  for (let cell = 0; cell < width * height; cell++) {
    const share = pixels[cell * 4 + 3] / OPAQUE;
    for (let c = 0; c < 3; c++) {
      light[cell * 3 + c] = known[pixels[cell * 4 + c]] * share + 1 - share;
    }
  }
  return { width, height, light, roots: light.map(Math.sqrt) };
}

/** Returns what somebody sees of a tint if the light has an angle. */
export function seen({ step, shades, mix, power, top }: Light, tint: Rgb, angle: number): Rgb {
  const place = Math.min(Math.max(angle / step, 0), shades.length - 1);
  const low = Math.floor(place);
  const [from, to] = [shades[low], shades[Math.min(low + 1, shades.length - 1)]];
  const lit = tint.map((value, c) => value * (from[c] + (to[c] - from[c]) * (place - low)));
  return mix.map((row) => {
    const strong = (row[0] * lit[0] + row[1] * lit[1] + row[2] * lit[2]) ** power;
    return (top * strong) / (strong + 1);
  }) as Rgb;
}

/** Everything that some tints can look like. */
export class Shades {
  /** Count of the levels of light. */
  readonly levels: number;
  /** Red, green and blue of all levels of the first tint, then of the next one. */
  readonly light: Float32Array;
  /** The square roots of them. */
  readonly roots: Float32Array;

  /** Works out all levels of all tints. */
  constructor(
    light: Light,
    readonly tints: Rgb[],
  ) {
    this.levels = ((light.shades.length - 1) * light.step - LOWEST) * FINE + 1;
    const all = tints.flatMap((tint) =>
      Array.from({ length: this.levels }, (_, level) => seen(light, tint, LOWEST + level / FINE)),
    );
    this.light = Float32Array.from(all.flat());
    this.roots = this.light.map(Math.sqrt);
  }

  /** Returns where the three numbers of the nearest level of a tint are. */
  at(tint: number, level: number): number {
    const near = Math.min(this.levels - 1, Math.max(0, Math.round(level)));
    return (tint * this.levels + near) * 3;
  }
}
