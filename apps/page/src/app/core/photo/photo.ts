// A photo as triangles with tints and light, and how close it is to its picture (docs/builder.md, "Photos").

import type { Dots } from './dots';
import { FINE, LOWEST, type Picture, type Shades, nameOf, written } from './light';
import { type Part, eachCell } from './painter';

/** Everything with one tint. Its dots are behind its other vertices in the list, and before them in the picture. */
export interface Layer extends Part {
  /** The tint, as red, green and blue with two hexadecimal digits each. */
  colour: string;
  /** The number of the first vertex of a dot. */
  first: number;
}

/** A photo. */
export interface Photo {
  /** Cells in a row. */
  width: number;
  /** Count of rows. */
  height: number;
  /** Its tints. */
  layers: Layer[];
  /** Count of all vertices. */
  vertices: number;
}

/** How a photo looks. */
export interface Look {
  /** Pixels in a row. */
  width: number;
  /** Count of rows. */
  height: number;
  /** Red, green, blue and opacity of all pixels. */
  pixels: Uint8ClampedArray<ArrayBuffer>;
  /** How far it is off, where less is better. */
  score: number;
}

const ZOOM = 2;
const WIDE = 0.7598;
const LOW = 0.4387;
const HIGH = 0.8774;
const NEAR = 0.25;
const BLUR = [0.266, 0.213, 0.109, 0.036, 0.009];
const LOOKS = 4096;

/** The part of a colour from 0 to 255 for each amount of light. */
const looks = Float32Array.from({ length: LOOKS + 1 }, (_, i) => written(i / LOOKS));

/** Returns the part of a colour for an amount of light. */
const lookOf = (light: number): number => looks[Math.round(Math.min(1, light) * LOOKS)];

/** Puts dots before triangles. */
export function photoOf(
  { width, height }: Picture,
  parts: Part[],
  { size, all }: Dots,
  shades: Shades,
): Photo {
  const layers = parts.map((part, i): Layer => ({
    spots: [...part.spots],
    light: [...part.light],
    index: [...part.index],
    colour: nameOf(shades.tints[i]),
    first: part.light.length,
  }));
  for (const [column, row, tint, level] of all) {
    const { spots, light, index } = layers[tint];
    const [x, y] = [(column + 0.5) * size, (row + 0.5) * size];
    const first = light.length;
    const add = (right: number, down: number): void => {
      spots.push(Math.min(width, Math.max(0, right)), Math.min(height, Math.max(0, down)));
      light.push(LOWEST + level / FINE);
      index.push(first + (index.length % 3));
    };
    add(x, y - HIGH * size);
    add(x + WIDE * size, y + LOW * size);
    add(x - WIDE * size, y + LOW * size);
  }
  const vertices = layers.reduce((sum, { light }) => sum + light.length, 0);
  return { width, height, layers, vertices };
}

/** Draws a photo with so many pixels for each cell. Returns the amounts of light. */
export function draw({ width, height, layers }: Photo, shades: Shades, zoom: number): Float32Array {
  const end = { width: width * zoom, height: height * zoom };
  const shown = new Float32Array(end.width * end.height * 3);
  for (const isDot of [false, true]) {
    layers.forEach(({ spots, light, index, first }, tint) => {
      const part = {
        spots: spots.map((value) => value * zoom),
        light: light.map((angle) => (angle - LOWEST) * FINE),
      };
      for (let i = 0; i < index.length; i += 3) {
        if (index[i] >= first !== isDot) continue;
        eachCell(
          index.slice(i, i + 3),
          part,
          (x, y, level) => {
            const at = shades.at(tint, level);
            const pixel = (y * end.width + x) * 3;
            for (let c = 0; c < 3; c++) shown[pixel + c] = shades.light[at + c];
          },
          end,
        );
      }
    });
  }
  return shown;
}

/** Blurs a picture along its rows or its columns. */
function blurred(from: Float32Array, step: number, isInner: (at: number) => boolean): Float32Array {
  return from.map((own, i) =>
    BLUR.reduce((sum, share, n) => {
      if (!n) return sum + own * share;
      const [low, high] = [i - n * step, i + n * step];
      return (
        sum +
        share * (isInner(low) && low >= 0 ? from[low] : own) +
        share * (isInner(high) && high < from.length ? from[high] : own)
      );
    }, 0),
  );
}

/** Returns how a picture looks from a normal distance. */
function fromAfar(light: Float32Array, width: number): Float32Array {
  const all = blurred(light.map(lookOf), 3, () => true);
  return blurred(all, width * 3, () => true);
}

/** Returns how far the numbers of two lists are apart. */
const apart = (one: Float32Array, other: Float32Array): number =>
  Math.sqrt(one.reduce((sum, value, i) => sum + (value - other[i]) ** 2, 0) / one.length);

/** Shows a photo, and tells how far it is off. */
export const lookAt = (photo: Photo, picture: Picture, shades: Shades): Look =>
  judged(draw(photo, shades, ZOOM), picture, ZOOM);

/** Shows amounts of light with so many pixels for each cell of a picture, and tells how far they are off. */
export function judged(shown: Float32Array, picture: Picture, zoom: number): Look {
  const { width, height } = picture;
  const pixels = new Uint8ClampedArray(width * height * zoom * zoom * 4);
  const small = new Float32Array(width * height * 3);
  const wanted = picture.light.map(lookOf);
  let sum = 0;
  for (let i = 0; i < shown.length / 3; i++) {
    const [x, y] = [i % (width * zoom), Math.floor(i / (width * zoom))];
    const cell = Math.floor(y / zoom) * width + Math.floor(x / zoom);
    for (let c = 0; c < 3; c++) {
      const look = lookOf(shown[i * 3 + c]);
      pixels[i * 4 + c] = look;
      small[cell * 3 + c] += shown[i * 3 + c] / zoom ** 2;
      sum += (look - wanted[cell * 3 + c]) ** 2;
    }
    pixels[i * 4 + 3] = 255;
  }
  const far = apart(fromAfar(small, width), fromAfar(picture.light, width));
  const near = Math.sqrt(sum / shown.length);
  return { width: width * zoom, height: height * zoom, pixels, score: far + NEAR * near };
}
