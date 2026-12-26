import { expect, test } from 'bun:test';

import { type Source, noteOf, sourceOf, titleOf } from './source';

const SOURCE: Source = {
  kind: 'path',
  isText: true,
  text: 'a = b\n"c"',
  font: 'Serif',
  colour: '#ff8800',
  name: '',
  picture: '',
  paints: { ffffff: '00ff00' },
  most: 3,
  isCutOut: false,
  vertices: 5000,
  made: 'shades',
  fineness: 80_000,
  labels: 400,
  turns: 70,
  detail: null,
  isFlat: true,
  thickness: 5,
  width: 640,
  ratio: 1.5,
  view: { at: [0.5, 0.25], wide: 0.4 },
  isStretched: false,
  isFollowed: true,
  bot: 'mimic',
  speed: 500,
  isRound: true,
  isDrawn: true,
  ink: '#00ff00',
  gap: 40,
  isOnly: false,
  aim: { place: [500, 0, 100], yaw: 0.5, isTop: false },
  wall: [2000, 1000],
  box: { middle: [500, 0, 100], size: [0, 640, 200] },
};

/** Writes and reads a shape with a picture. */
const written = (picture: string) =>
  sourceOf(noteOf({ ...SOURCE, picture }, () => ({ picture: 'simple' })));

test('settings survive the file', () => {
  expect(sourceOf(noteOf(SOURCE, () => ({})))).toEqual(SOURCE);
  expect(titleOf(SOURCE)).toBe('a = b "c"');
});

test('a shape from before there were vertices keeps its detail', () => {
  const { vertices, turns, ...before } = SOURCE;
  const read = sourceOf(JSON.stringify({ ...before, detail: 40 }));
  expect(read).toEqual({ ...SOURCE, vertices: 3000, turns: 50, detail: 40 });
  expect([vertices, turns]).toEqual([5000, 70]);
});

test('only a long picture becomes a simpler one', () => {
  expect(written('<svg/>')?.picture).toBe('<svg/>');
  expect(written('x'.repeat(30_000))?.picture).toBe('simple');
});

test('damaged settings get their usual values', () => {
  expect(sourceOf('{')).toBeNull();
  expect(sourceOf('null')).toBeNull();
  expect(
    sourceOf(JSON.stringify({ ...SOURCE, aim: { place: [1, 2], yaw: 0, isTop: true } })),
  ).toBeNull();
  const odd = {
    ...SOURCE,
    kind: 'wall',
    width: 'wide',
    colour: 'red; x',
    paints: { ffffff: 'url(x)', '000000': 'ff0000' },
    ratio: 0,
    view: { at: [0.5, 2], wide: 1 },
    wall: [1],
    box: {},
  };
  const read = sourceOf(JSON.stringify(odd));
  expect(read).toMatchObject({
    kind: 'prop',
    width: 100,
    colour: '#ffffff',
    ratio: null,
    view: null,
    wall: null,
    box: null,
  });
  expect(read?.paints).toEqual({ '000000': 'ff0000' });
});
