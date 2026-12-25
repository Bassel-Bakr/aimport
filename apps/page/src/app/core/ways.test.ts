// Tests of what a setting does to the way of a bot.

import { expect, test } from 'bun:test';

import type { Field, Scene } from './data';
import { compared, othersOf } from './ways';

/** Builds a setting. */
const field = (value: string, more: Partial<Field> = {}): Field => ({
  key: 'Speed',
  label: null,
  kind: 'number',
  unit: '',
  value,
  options: [],
  ...more,
});

/** Builds a scene in which bots are beside each other, ten metres in front of the player. */
const scene = (...ways: number[][]): Scene =>
  ({
    rate: 30,
    eyes: [0, 0, 100],
    player: [],
    bots: [{ radius: 30, height: 60 }],
    tracks: ways.map((way) =>
      way.flatMap((y) => (y < 0 ? [-1, 0, 0, 0, 1, 1] : [0, 1000, y, 100, 1, 1])),
    ),
  }) as unknown as Scene;

test('a number is doubled first, and halved if that changes nothing', () => {
  expect(othersOf(field('2.5'))).toEqual(['5.0', '1.25']);
  expect(othersOf(field('5', { kind: 'whole' }))).toEqual(['10', '2']);
  expect(othersOf(field('0.3', { key: 'MinLRTimeChange' }))).toEqual(['0.15', '0.6']);
  expect(othersOf(field('0.0', { unit: 'cm/s' }))).toEqual(['500.0']);
  expect(othersOf(field('0'))).toEqual(['1']);
});

test('a switch is turned around, and a choice takes the next one', () => {
  expect(othersOf(field('true', { kind: 'switch' }))).toEqual(['false']);
  const options = ['A', 'B'];
  expect(othersOf(field('B', { kind: 'text', options }))).toEqual(['A']);
  expect(othersOf(field('B', { kind: 'text', options: ['B'] }))).toEqual([]);
  expect(othersOf(field('Some name', { kind: 'text' }))).toEqual([]);
});

test('the bot whose way changes most is shown', () => {
  const ways = compared(scene([0, 0], [0, 50]), scene([0, 5], [0, 150]));
  expect(ways?.lanes[1][1]?.x).toBeGreaterThan(0.1);
  expect(ways?.lanes[0]).toHaveLength(2);
  const [left, low, right, top] = ways?.box ?? [0, 0, 0, 0];
  expect(left).toBeLessThan(0);
  expect(right).toBeGreaterThan(0);
  expect(top).toBeCloseTo(-low);
});

test('nothing is shown if all bots move the same', () => {
  expect(compared(scene([0, 40]), scene([0, 45]))).toBeNull();
  expect(compared(scene(), scene())).toBeNull();
});

test('a bot that is not there leaves a gap', () => {
  const ways = compared(scene([-1, 0, 0]), scene([-1, 0, 900]));
  expect(ways?.lanes[0].map((it) => it?.isNew)).toEqual([undefined, true, false]);
  expect(ways?.lanes[1][2]?.isNew).toBe(true);
});
