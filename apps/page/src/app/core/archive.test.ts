// Tests for finding the archive of an installed game.

import { expect, test } from 'bun:test';

import { among, placesOf } from './archive';

const PATH = 'common/Game/Content/Made.pak';

test('the archive is found by its name', () => {
  const files = ['Other.pak', 'made.PAK', 'Made.txt'].map((name) => new File([], name));
  expect(among(files, PATH)?.name).toBe('made.PAK');
  expect(among(files.slice(2), PATH)).toBeNull();
});

test('each folder on its path can have it', () => {
  expect(placesOf(PATH)).toEqual([PATH, 'Game/Content/Made.pak', 'Content/Made.pak', 'Made.pak']);
});
