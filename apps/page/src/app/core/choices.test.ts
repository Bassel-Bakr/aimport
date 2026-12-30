// Checks the words of the choices (docs/porting-followup.md, C-123).

import { expect, test } from 'bun:test';

import { type Offer, WORDS, isTicked } from './choices';

const offer = (key: string, is_on: boolean): Offer => ({ key, is_on, is_recommended: true });

test('every choice of the converter has words', async () => {
  const core = new URL('../../../../../core/contracts/src/choices.rs', import.meta.url);
  const code = await Bun.file(core).text();
  const keys = [...code.matchAll(/Self::\w+ => "([a-z]+)"/g)].map(([, key]) => key);
  expect(keys.length).toBeGreaterThan(0);
  expect(Object.keys(WORDS).toSorted()).toEqual(keys.toSorted());
});

test('a choice is only on if it is offered and ticked', () => {
  const offers = [offer('leap', true), offer('doors', false)];
  expect(['leap', 'doors', 'touch'].map((key) => isTicked(offers, key))).toEqual([
    true,
    false,
    false,
  ]);
});
