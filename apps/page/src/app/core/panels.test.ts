// Tests of the places of the panels.

import { expect, test } from 'bun:test';

import { FIRST, type Places, dropped, isUsual, nudged, placesOf, widthOf } from './panels';

const TWO: Places = placesOf({ left: ['map', 'save'], right: ['bot'] });

test('without anything known, all panels are where they are at first', () => {
  for (const value of [null, 5, {}, { left: 'map', right: [7] }]) {
    expect(placesOf(value)).toEqual(FIRST);
  }
  expect(isUsual(placesOf(null))).toBe(true);
});

test('each panel is there once, in the order that is known', () => {
  const places = placesOf({ left: ['map', 'map', 'gone', 'save', 'bot'], right: ['bot', 'about'] });
  const all = [...places.left, ...places.right];
  expect(all.toSorted()).toEqual(FIRST.left.toSorted());
  expect(places.left.indexOf('map')).toBeLessThan(places.left.indexOf('save'));
  expect(places.right).toEqual(['about']);
  expect(isUsual(places)).toBe(false);
});

test('a new panel comes after the one that is before it at first', () => {
  const left = FIRST.left.filter((id) => id !== 'points').toReversed();
  const places = placesOf({ left, right: [] });
  expect(places.left[places.left.indexOf('map') + 1]).toBe('points');
});

test('a panel can be dropped before another one, at the end and on the other side', () => {
  expect(dropped(FIRST, { id: 'bot', side: 'left', before: 'save' }).left[0]).toBe('bot');
  expect(dropped(FIRST, { id: 'save', side: 'left', before: null }).left.at(-1)).toBe('save');
  const places = dropped(TWO, { id: 'map', side: 'right', before: 'bot' });
  expect(places.right).toEqual(['map', 'bot']);
  expect(places.left).not.toContain('map');
});

test('a panel dropped before itself goes to the end', () => {
  expect(dropped(FIRST, { id: 'save', side: 'left', before: 'save' }).left.at(-1)).toBe('save');
});

test('arrow keys skip panels that are not there', () => {
  const there = ['save', 'bot'] as const;
  expect(nudged(FIRST, 'bot', 'ArrowUp', [...there])?.before).toBe('save');
  expect(nudged(FIRST, 'save', 'ArrowDown', [...there])).toEqual({
    id: 'save',
    side: 'left',
    before: null,
  });
  expect(nudged(FIRST, 'save', 'ArrowUp', [...there])).toBeNull();
  expect(nudged(FIRST, 'bot', 'ArrowDown', [...there])).toBeNull();
  expect(nudged(FIRST, 'bot', 'ArrowRight', [...there])?.side).toBe('right');
  expect(nudged(FIRST, 'bot', 'ArrowLeft', [...there])).toBeNull();
  expect(nudged(FIRST, 'bot', 'x', [...there])).toBeNull();
});

test('a side has limits', () => {
  expect([10, 300.4, 5000].map(widthOf)).toEqual([272, 300, 720]);
});
