import { describe, expect, test } from 'bun:test';

import {
  type Stand,
  cornersOf,
  filled,
  moved,
  refitted,
  shownOf,
  whole,
  within,
  zoomOf,
  zoomed,
} from './framing';

/** A picture of 200 × 100 cells that counts as a whole, in a square frame. */
const SQUARE: Stand = {
  picture: [200, 100],
  box: [
    [0, 0],
    [200, 100],
  ],
  ratio: 1,
};

/** Rounds corners, because shares are never exact. */
const rounded = (corners: number[][]): number[][] =>
  corners.map((spot) => spot.map((value) => Math.round(value * 1000) / 1000 + 0));

describe('the frame of a picture', () => {
  test('is full at 100 %, or has the whole picture', () => {
    expect(rounded(cornersOf(filled(SQUARE), SQUARE))).toEqual([
      [50, 0],
      [150, 100],
    ]);
    expect(rounded(cornersOf(whole(SQUARE), SQUARE))).toEqual([
      [0, -50],
      [200, 150],
    ]);
    expect(zoomOf(filled(SQUARE), SQUARE)).toBeCloseTo(1);
    expect(zoomOf(whole(SQUARE), SQUARE)).toBeCloseTo(0.5);
  });

  test('only looks at what counts in the picture', () => {
    const letter: Stand = {
      ...SQUARE,
      box: [
        [100, 20],
        [140, 60],
      ],
    };
    expect(rounded(cornersOf(filled(letter), letter))).toEqual(letter.box);
  });

  test('stays full while a large picture moves', () => {
    const right = moved(filled(SQUARE), SQUARE, [0.25, 0.25]);
    expect(rounded(cornersOf(right, SQUARE))).toEqual([
      [25, 0],
      [125, 100],
    ]);
    expect(rounded(cornersOf(moved(right, SQUARE, [9, 0]), SQUARE))[0]).toEqual([0, 0]);
  });

  test('keeps a small picture inside', () => {
    const top = moved(whole(SQUARE), SQUARE, [0, -9]);
    expect(rounded(cornersOf(top, SQUARE))).toEqual([
      [0, 0],
      [200, 200],
    ]);
  });

  test('zooms to where the mouse is', () => {
    const near = zoomed(filled(SQUARE), SQUARE, 2, [0, 1]);
    expect(rounded(cornersOf(near, SQUARE))).toEqual([
      [50, 50],
      [100, 100],
    ]);
    expect(zoomOf(zoomed(near, SQUARE, 1e9), SQUARE)).toBeCloseTo(20);
    expect(zoomOf(zoomed(near, SQUARE, 0), SQUARE)).toBeCloseTo(0.1);
  });

  test('gets another shape without stretching the picture', () => {
    const wide = { ...SQUARE, ratio: 4 };
    expect(zoomOf(refitted(filled(SQUARE), SQUARE, wide), wide)).toBeCloseTo(1);
    expect(refitted(whole(SQUARE), SQUARE, wide)).toEqual(whole(wide));
  });

  test('is the same for the part of the picture that it shows', () => {
    const view = moved(whole(SQUARE), SQUARE, [0, 0.1]);
    const shown = shownOf(view, SQUARE);
    expect(rounded(shown)).toEqual(SQUARE.box);
    const near = zoomed(filled(SQUARE), SQUARE, 2, [0, 1]);
    const part: Stand = { ...SQUARE, picture: [50, 50] };
    expect(rounded(cornersOf(within(near, SQUARE, shownOf(near, SQUARE)), part))).toEqual([
      [0, 0],
      [50, 50],
    ]);
  });
});
