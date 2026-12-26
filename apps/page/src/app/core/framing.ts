// Which part of a picture is in the frame of a shape (docs/builder.md, "The frame").

import type { Spot } from './shape';

/** The part of a picture that is in the frame. Both are shares of the picture, so they fit it in any size. */
export interface View {
  /** What is in the middle of the frame. */
  at: Spot;
  /** How wide the frame is. */
  wide: number;
}

/** What a view is reckoned with. */
export interface Stand {
  /** The width and height of the picture in cells. */
  picture: Spot;
  /** The corners of what counts in it, in cells. */
  box: [Spot, Spot];
  /** How many times as wide as high the frame is. */
  ratio: number;
}

/** The least and the largest zoom. With 1, the picture just fills the frame. */
const ZOOMS = [0.1, 20];
/** Largest difference between two numbers that count as the same. */
const SAME = 1e-6;
/** How many parts of a cell are told apart. */
const PARTS = 1e6;

/** Returns the width and height of what counts in the picture. */
const sizeOf = ({ box: [low, high] }: Stand): Spot => [
  Math.max(high[0] - low[0], 1),
  Math.max(high[1] - low[1], 1),
];

/** Returns how wide the frame is in cells if the picture just fills it. */
function filling(stand: Stand): number {
  const [width, height] = sizeOf(stand);
  return Math.min(width, height * stand.ratio);
}

/** Returns how wide it is in cells if the whole picture is just in it. */
function holding(stand: Stand): number {
  const [width, height] = sizeOf(stand);
  return Math.max(width, height * stand.ratio);
}

/** Returns the view of the middle of the picture with a frame that is so many cells wide. */
function central({ picture, box: [low, high] }: Stand, cells: number): View {
  const at = [0, 1].map((axis) => (low[axis] + high[axis]) / 2 / picture[axis]) as Spot;
  return { at, wide: cells / picture[0] };
}

/** Returns the view in which the picture just fills the frame. */
export const filled = (stand: Stand): View => central(stand, filling(stand));

/** Returns the view in which the frame is so many times as wide as what counts in the picture. */
export const spanning = (stand: Stand, times: number): View =>
  central(stand, sizeOf(stand)[0] * times);

/** Returns the view in which the whole picture is just in the frame. */
export const whole = (stand: Stand): View => central(stand, holding(stand));

/** Returns the corners of the frame in cells of the picture. */
export function cornersOf({ at, wide }: View, { picture, ratio }: Stand): [Spot, Spot] {
  const half: Spot = [(wide * picture[0]) / 2, (wide * picture[0]) / ratio / 2];
  const corner = (side: number): Spot =>
    [0, 1].map((axis) => at[axis] * picture[axis] + side * half[axis]) as Spot;
  return [corner(-1), corner(1)];
}

/** Returns how large the picture is. With 1, it just fills the frame. */
export const zoomOf = ({ wide }: View, stand: Stand): number =>
  filling(stand) / (wide * stand.picture[0]);

/** Moves a view so that the picture fills the frame, or is inside of it if it is smaller. */
function kept(view: View, stand: Stand): View {
  const { picture, box } = stand;
  const [low, high] = cornersOf(view, stand);
  const at = [0, 1].map((axis) => {
    const half = (high[axis] - low[axis]) / 2;
    const ends = [box[0][axis] + half, box[1][axis] - half];
    const middle = Math.max(
      Math.min(...ends),
      Math.min(Math.max(...ends), view.at[axis] * picture[axis]),
    );
    return middle / picture[axis];
  }) as Spot;
  return { ...view, at };
}

/** Moves the picture by shares of the frame, to the right and down. */
export function moved({ at, wide }: View, stand: Stand, [right, down]: Spot): View {
  const { picture, ratio } = stand;
  const high = (wide * picture[0]) / ratio / picture[1];
  return kept({ at: [at[0] - right * wide, at[1] - down * high], wide }, stand);
}

/** Gives the picture another size. What is at a spot of the frame, in shares of it, stays there. */
export function zoomed(
  view: View,
  stand: Stand,
  zoom: number,
  [right, down]: Spot = [0.5, 0.5],
): View {
  const least = Math.min(ZOOMS[0], zoomOf(whole(stand), stand) / 2);
  const wanted = Math.min(ZOOMS[1], Math.max(least, zoom));
  const wide = filling(stand) / wanted / stand.picture[0];
  const [low, high] = cornersOf(view, stand);
  const by = wide / view.wide;
  const at = [right, down].map((share, axis) => {
    const length = high[axis] - low[axis];
    return (low[axis] + share * length - (share - 0.5) * length * by) / stand.picture[axis];
  }) as Spot;
  return kept({ at, wide }, stand);
}

/** Returns the view for a frame with another ratio: as full as before, or with the whole picture if it was in the old one. */
export function refitted(view: View, before: Stand, after: Stand): View {
  const zoom = zoomOf(view, before);
  const isWhole = zoom < 1 - SAME && Math.abs(zoom - zoomOf(whole(before), before)) < SAME;
  return isWhole ? whole(after) : zoomed(view, after, zoom);
}

/** Returns the corners of what is in the frame and in the picture, in cells. */
export function shownOf(view: View, stand: Stand): [Spot, Spot] {
  const inside = (value: number, axis: number): number =>
    Math.round(Math.min(Math.max(value, 0), stand.picture[axis]) * PARTS) / PARTS;
  return cornersOf(view, stand).map((corner) => corner.map(inside)) as [Spot, Spot];
}

/** Returns the same view for a picture that is only a part of the old one, with these corners. */
export function within({ at, wide }: View, { picture }: Stand, [low, high]: [Spot, Spot]): View {
  const share = (axis: number): number =>
    (at[axis] * picture[axis] - low[axis]) / (high[axis] - low[axis]);
  return { at: [share(0), share(1)], wide: (wide * picture[0]) / (high[0] - low[0]) };
}
