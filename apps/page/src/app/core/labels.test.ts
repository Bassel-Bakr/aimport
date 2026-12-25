import { expect, test } from 'bun:test';

import type { Item } from './data';
import { type Frame, carried, plain } from './forming';
import { boxOfLabels, placed } from './labels';
import type { Written } from './photo/signs';
import { type Vec3, axes, dot, scale } from './vectors';

/** A picture of 8 × 4 cells with 100 cm each, for somebody who looks along the first axis. */
const FRAME: Frame = { middle: [500, 0, 200], yaw: 0, size: 50, centre: [8, 4] };

/** Two labels beside each other. The second one is larger and before the first one. */
const LABELS: Written[] = [
  { colour: 'ff0000', text: '||\n||', middle: [2, 2], size: [1, 1], layer: 0 },
  { colour: '0000ff', text: '|', middle: [6, 2], size: [2, 2], layer: 1 },
];

/** Leaves a place where it is. */
const same = (place: Vec3): Vec3 => place;

test('labels stand where their cells are', () => {
  const { labels, turn } = placed(LABELS, FRAME, 2, same);
  expect(labels.map(({ middle }) => middle.map(Math.round))).toEqual([
    [500, -200, 200],
    [500, 200, 200],
  ]);
  expect(labels[1].middle[0]).toBeCloseTo(499.9);
  expect(labels.map(({ size }) => size)).toEqual([1300, 2600]);
  expect(labels[0].tall * 1300).toBeCloseTo(200);
  expect(Math.abs(turn[2])).toBeCloseTo(180);
});

test('the box is around all signs', () => {
  const box = boxOfLabels(LABELS, FRAME, 2);
  const [left, right] = [-200 - 210, 200 + 120];
  expect(box?.middle.map((value) => Math.round(value * 100) / 100)).toEqual([
    499.95,
    (left + right) / 2,
    200,
  ]);
  expect(box?.size.map((value) => Math.round(value * 100) / 100)).toEqual([0.1, 730, 338]);
  expect(boxOfLabels([], FRAME, 2)).toBeNull();
});

test('labels go where somebody has moved the old ones, and grow with them', () => {
  const box = boxOfLabels(LABELS, FRAME, 2);
  if (!box?.axes) throw new Error('it has a box');
  const [ahead, right, up] = axes({ yaw: Math.PI / 2, pitch: 0 });
  const item = {
    middle: [0, 900, 300],
    size: [box.size[0], box.size[1] * 2, box.size[2] * 3],
    axes: [scale(ahead, -1), scale(right, -1), up],
  } as Item;
  const old = plain(item, box);
  const { labels, turn } = placed(LABELS, FRAME, 2, (place) => carried(old.item, old.box, place));
  expect(labels[0].size).toBeCloseTo(2600);
  expect(labels[0].tall * 2600).toBeCloseTo(600);
  expect(turn[2]).toBeCloseTo(-90);
  expect(labels[0].middle[0] - labels[1].middle[0]).toBeCloseTo(800);
  expect(labels[0].middle[1] - labels[1].middle[1]).toBeCloseTo(0.1);
});

test('labels of one layer are in one plane, however the picture is turned', () => {
  const frame = { ...FRAME, yaw: 2.526 };
  const many = Array.from({ length: 40 }, (_, i): Written => ({
    ...LABELS[0],
    middle: [i / 5, i % 7],
    layer: i % 4,
  }));
  const { labels, turn } = placed(many, frame, 2, same);
  const [ahead] = axes({ yaw: (turn[2] * Math.PI) / 180, pitch: 0 });
  const depths = labels.map(({ middle }) => dot(middle, ahead));
  depths.forEach((depth, i) => expect(depth - depths[0]).toBeCloseTo((i % 4) * 0.1, 3));
});
