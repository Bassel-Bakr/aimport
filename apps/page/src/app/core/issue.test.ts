import { expect, test } from 'bun:test';

import { type Known, issueLink } from './issue';

/** Returns what the form is filled with. */
const fields = (known: Known): Record<string, string> =>
  Object.fromEntries(new URL(issueLink(known)).searchParams);

const CASES: [string, Known, Record<string, string>][] = [
  [
    'the direction of a conversion',
    { version: '1.0.0', games: ['KovaaKs', 'Aimbeast'], error: '' },
    { template: 'bug.yml', version: '1.0.0', direction: 'KovaaKs to Aimbeast' },
  ],
  [
    'an error without the folders of Windows',
    { version: '1.0.0', games: ['KovaaKs'], error: 'C:\\Users\\Some One\\a b.sce: no map' },
    { template: 'bug.yml', version: '1.0.0', actual: 'a b.sce: no map' },
  ],
  [
    'an error without the folders of Linux',
    { version: '1.0.0', games: [], error: '/home/someone/a.scen has 3/4 of a map' },
    { template: 'bug.yml', version: '1.0.0', actual: 'a.scen has 3/4 of a map' },
  ],
];

test.each(CASES)('the form knows %s', (_, known, wanted) => {
  expect(fields(known)).toEqual(wanted);
});
