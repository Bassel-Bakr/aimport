// Tests for the files that the browser version hands out.

import { expect, test } from 'bun:test';

import { advice } from './download';

test('several files are unpacked, and one is put into its folder', () => {
  const several = advice({ name: 'A.zip', folder: '', games: ['Aimbeast'], count: 6 });
  expect(several).toContain('6 files. Unpack it in');
  expect(several).toContain('with Aimbeast.');
  const one = advice({ name: 'A.sce', folder: 'common/X', games: ['KovaaKs'], count: 1 });
  expect(one).toContain('Put it into “common/X” in');
});
