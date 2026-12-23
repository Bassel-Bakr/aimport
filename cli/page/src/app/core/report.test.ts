// Tests for reading a report.

import { expect, test } from 'bun:test';

import { read } from './report';

test('what is lost comes first, with its reasons', () => {
  const report = [
    'Converted:',
    '  the map',
    '',
    'Not converted:',
    '  the sounds',
    '      the other game has its own',
  ].join('\n');
  expect(read(report)).toEqual([
    {
      name: 'Not converted',
      remarks: [{ text: 'the sounds', reasons: ['the other game has its own'] }],
    },
    { name: 'Converted', remarks: [{ text: 'the map', reasons: [] }] },
  ]);
});

test('an empty report has no parts', () => {
  expect(read('')).toEqual([]);
});
