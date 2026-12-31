// Tests for what is drawn.

import { expect, test } from 'bun:test';

import type { ThingKind } from './data';
import { isHidden } from './view';

test('what ends the run is only drawn with invisible walls', () => {
  const kinds: ThingKind[] = ['wall', 'scenery', 'glass', 'move', 'throw'];
  const others: ThingKind[] = ['unseen', 'clip', 'shots', 'pad', 'hurt'];
  expect(kinds.filter((kind) => isHidden({ kind }))).toEqual([]);
  expect(others.filter((kind) => isHidden({ kind }))).toEqual(others);
});
