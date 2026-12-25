// Puts a picture of text labels into the map (docs/builder.md, "Text labels").

import type { Writing } from './data';
import { type Box, type Frame, placeAt } from './forming';
import { ACROSS, DOWN, HIGH, WIDE, type Written } from './photo/signs';
import { type Vec3, axes, each, length, minus, plus, scale, turnOf } from './vectors';

const LETTER = (ACROSS * 26) / 6;
const LAYER = 0.1;
const DEEPEST = 10;
const FINE = 1e4;

/** Rounds a length to a thousandth of a millimetre, so that labels keep their order in depth. */
const exact = (long: number): number => Math.round(long * FINE) / FINE;

/** Returns the largest of some numbers. */
const largest = (numbers: number[]): number => numbers.reduce((a, b) => Math.max(a, b), -Infinity);

/** Returns a way that is 1 long, or the opposite one. */
const unit = (way: Vec3, sign: number): Vec3 => scale(way, sign / length(way));

/** Returns the centimetres from one layer to the next. */
const layerOf = (labels: Written[]): number =>
  Math.min(LAYER, DEEPEST / Math.max(1, largest(labels.map(({ layer }) => layer))));

/** Returns the frame of the cells of a picture that has so many cells of another frame in each of its own. */
const finer = (frame: Frame, by: number): Frame => ({
  ...frame,
  size: frame.size * by,
  centre: [frame.centre[0] / by, frame.centre[1] / by],
});

/** Returns the ends of what the signs of a label fill: left, right, top and bottom. */
function endsOf({ text, middle: [x, y], size }: Written): [number, number, number, number] {
  const lines = text.split('\n');
  const columns = largest(lines.map((line) => line.length));
  const across = (((columns - 1) * ACROSS + WIDE) / 2) * size[0];
  const down = (((lines.length - 1) * DOWN + HIGH) / 2) * size[1];
  return [x - across, x + across, y - down, y + down];
}

/** Returns the box around labels, as they stand. A cell of their picture has so many cells of the frame. */
export function boxOfLabels(labels: Written[], frame: Frame, by: number): Box | null {
  if (!labels.length) return null;
  const own = finer(frame, by);
  const ends = labels.map(endsOf);
  const [left, top] = [0, 2].map((i) => -largest(ends.map((end) => -end[i])));
  const [right, bottom] = [1, 3].map((i) => largest(ends.map((end) => end[i])));
  const depth = largest(labels.map(({ layer }) => layer)) * layerOf(labels);
  const [ahead, side, up] = axes({ yaw: frame.yaw, pitch: 0 });
  return {
    middle: placeAt(own, [(left + right) / 2, (top + bottom) / 2], -depth / 2),
    size: [depth, (right - left) * own.size, (bottom - top) * own.size * (own.tall ?? 1)],
    axes: [scale(ahead, -1), scale(side, -1), up],
  };
}

/** Returns what the copy needs for labels, if everything goes to another place. */
export function placed(
  labels: Written[],
  frame: Frame,
  by: number,
  moved: (place: Vec3) => Vec3,
): Writing {
  const own = finer(frame, by);
  const from = moved(own.middle);
  const [ahead, side, up] = axes({ yaw: own.yaw, pitch: 0 }).map((way) =>
    minus(moved(plus(own.middle, way)), from),
  );
  const layer = layerOf(labels);
  const letter = LETTER * own.size * length(side);
  const line = DOWN * own.size * (own.tall ?? 1) * length(up);
  return {
    labels: labels.map(({ colour, text, middle, size: [wide, high], layer: count }) => ({
      colour,
      text,
      size: exact(letter * wide),
      tall: (line * high) / exact(letter * wide),
      middle: each(moved(placeAt(own, middle, -count * layer)), exact),
    })),
    turn: turnOf([unit(ahead, -1), unit(side, -1), unit(up, 1)]),
  };
}
