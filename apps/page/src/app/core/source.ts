// How shapes were imported, so that somebody can change them later (docs/builder.md).

import type { Aim, Box } from './forming';
import type { View } from './framing';

/** What a shape becomes. */
export type ShapeKind = 'prop' | 'path' | 'spawns';

/** What a prop is made of: areas that have one colour each, triangles with shades, or text labels. */
export type Make = 'areas' | 'shades' | 'labels';

/** The settings of a shape. */
export interface Source {
  /** What it becomes. */
  kind: ShapeKind;
  /** Whether it is text. */
  isText: boolean;
  /** The text. */
  text: string;
  /** The name of its font. */
  font: string;
  /** The colour of the text, such as `#ff8800`. */
  colour: string;
  /** The name of the file. */
  name: string;
  /** The picture as an address, or the text of an SVG. */
  picture: string;
  /** The colours that replace those of the picture, both without a hash. */
  paints: Record<string, string>;
  /** The largest number of colours. */
  most: number;
  /** Whether the background is no part of it. */
  isCutOut: boolean;
  /** The largest number of vertices of its mesh, if it is made of areas. */
  vertices: number;
  /** What a prop is made of. */
  made: Make;
  /** The largest number of vertices if it is made of shades. */
  fineness: number;
  /** The largest number of text labels if it is made of them. */
  labels: number;
  /** The largest number of turns of its path. */
  turns: number;
  /** How closely it follows the picture in percent, if it is from before there were such numbers. */
  detail: number | null;
  /** Whether only the front is there. */
  isFlat: boolean;
  /** How thick it is in centimetres. */
  thickness: number;
  /** How wide it is in centimetres. */
  width: number;
  /** How many times as wide as high its frame is, if somebody chose that. */
  ratio: number | null;
  /** Which part of the picture is in the frame, if that is not simply all of it. */
  view: View | null;
  /** Whether it has exactly the size of the wall that it replaced. */
  isStretched: boolean;
  /** Whether a bot flies along the edge of a prop. */
  isFollowed: boolean;
  /** The bot that gets a path. */
  bot: string;
  /** The speed of the bot in centimetres in each second. */
  speed: number;
  /** Whether the end of a line leads straight back to its start. */
  isRound: boolean;
  /** Whether the player sees the path. */
  isDrawn: boolean;
  /** The colour of the path. */
  ink: string;
  /** The distance between two spawn points in centimetres. */
  gap: number;
  /** Whether these take the place of the old spawn points. */
  isOnly: boolean;
  /** Where it stands. */
  aim: Aim;
  /** The width and height of the wall that it replaced, if it did that. */
  wall: [number, number] | null;
  /** The box around it before somebody moved it, if it has a mesh. */
  box: Box | null;
}

const LONGEST = 20_000;
/** The settings of a new shape. */
export const FIRST: Omit<Source, 'aim'> = {
  kind: 'prop',
  isText: false,
  text: 'AIM',
  font: 'Mono',
  colour: '#ffffff',
  name: '',
  picture: '',
  paints: {},
  most: 1,
  isCutOut: true,
  vertices: 3000,
  made: 'areas',
  fineness: 50_000,
  labels: 1000,
  turns: 50,
  detail: null,
  isFlat: false,
  thickness: 10,
  width: 100,
  ratio: null,
  view: null,
  isStretched: false,
  isFollowed: false,
  bot: '',
  speed: 800,
  isRound: false,
  isDrawn: false,
  ink: '#ffffff',
  gap: 100,
  isOnly: true,
  wall: null,
  box: null,
};

/** Tells whether something is a list of so many numbers. */
const isNumbers = (value: unknown, count: number): boolean =>
  Array.isArray(value) && value.length === count && value.every(Number.isFinite);

/** Tells whether something is a place that somebody looked at. */
const isAim = (value: unknown): value is Aim => {
  const { place, yaw, isTop } = (value ?? {}) as Partial<Aim>;
  return isNumbers(place, 3) && Number.isFinite(yaw) && typeof isTop === 'boolean';
};

/** Tells whether something is a length of more than nothing. */
const isLength = (value: unknown): value is number => Number.isFinite(value) && Number(value) > 0;

/** Tells whether something is a part of a picture. */
const isView = (value: unknown): value is View => {
  const { at, wide } = (value ?? {}) as Partial<View>;
  return isNumbers(at, 2) && !!at?.every((share) => share >= 0 && share <= 1) && isLength(wide);
};

/** Tells whether something is a box. */
const isBox = (value: unknown): value is Box => {
  const { middle, size, axes } = (value ?? {}) as Partial<Box>;
  const isTurned = Array.isArray(axes) && axes.length === 3 && axes.every((it) => isNumbers(it, 3));
  return isNumbers(middle, 3) && isNumbers(size, 3) && (axes === undefined || isTurned);
};

/** Keeps the colours among some values. */
const coloursOf = (value: unknown): Record<string, string> =>
  Object.fromEntries(
    Object.entries(value ?? {}).filter((pair) =>
      pair.every((colour) => /^[\da-f]{6}$/iu.test(String(colour))),
    ),
  );

/** Tells whether something is a colour with a hash. */
const isColour = (value: unknown): boolean => /^#[\da-f]{6}$/iu.test(String(value));

/** Writes the settings of a shape for the file of its scenario, with those of a simpler picture if its own one is long. */
export const noteOf = (source: Source, simple: () => Partial<Source>): string =>
  JSON.stringify({ ...source, ...(source.picture.length > LONGEST ? simple() : {}) });

/** Reads the settings of a shape. Files can come from anybody, so what is not as it should be gets its usual value. */
export function sourceOf(note: string): Source | null {
  let read: Partial<Record<keyof Source, unknown>>;
  try {
    read = (JSON.parse(note) ?? {}) as typeof read;
  } catch {
    return null;
  }
  if (!isAim(read.aim)) return null;
  const known = Object.entries(FIRST).map(([key, usual]) => {
    const value = read[key as keyof Source];
    const isUsable =
      usual !== null && typeof value === typeof usual && (value !== '' || usual === '');
    return [key, isUsable ? value : usual];
  });
  return {
    ...(Object.fromEntries(known) as typeof FIRST),
    kind: (['prop', 'path', 'spawns'] as const).find((kind) => kind === read.kind) ?? FIRST.kind,
    made: (['shades', 'labels'] as const).find((made) => made === read.made) ?? FIRST.made,
    colour: isColour(read.colour) ? String(read.colour) : FIRST.colour,
    ink: isColour(read.ink) ? String(read.ink) : FIRST.ink,
    paints: coloursOf(read.paints),
    detail: typeof read.detail === 'number' ? read.detail : null,
    ratio: isLength(read.ratio) ? read.ratio : null,
    view: isView(read.view) ? read.view : null,
    aim: read.aim,
    wall: isNumbers(read.wall, 2) ? (read.wall as [number, number]) : null,
    box: isBox(read.box) ? read.box : null,
  };
}

/** Tells whether a shape is a photo, made of shades or of text labels. */
export const isPhoto = ({ kind, isText, made }: Source): boolean =>
  kind === 'prop' && !isText && made !== 'areas';

/** Returns what somebody calls a shape. */
export const titleOf = ({ isText, text, name }: Source): string =>
  isText ? text.trim().replaceAll(/\s+/gu, ' ') : name.replace(/\.[^.]*$/u, '');
