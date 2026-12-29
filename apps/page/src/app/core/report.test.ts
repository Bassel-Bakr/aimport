// Tests for reading a report.

import { expect, test } from 'bun:test';
import { Glob } from 'bun';

import type { Note } from './data';
import { HARMLESS, partsOf, read } from './report';

const ROOT = `${import.meta.dir}/../../../../..`;

/** Returns a report with one part. */
const report = (part: string, ...lines: string[]): string => [`${part}:`, ...lines, ''].join('\n');

test('what is lost comes first, with its reasons as sentences', () => {
  const text = [
    report('Converted', '  ScorePerKill=10.0 -> ScorePerKill = 10'),
    report('Not converted', '  the whole scenario', '      the other game has its own sounds'),
  ].join('');
  expect(read(`${text}52 settings are at their defaults.\n`)).toEqual([
    {
      state: 'left',
      kind: 'Scenario',
      name: 'The whole scenario',
      texts: ['The other game has its own sounds.'],
      isNew: false,
      files: ['the whole scenario'],
    },
    {
      state: 'same',
      kind: 'Setting',
      name: 'ScorePerKill',
      texts: ['ScorePerKill = 10'],
      isNew: true,
      files: ['ScorePerKill=10.0 → ScorePerKill = 10'],
    },
  ]);
});

test('what is always left out has its own name', () => {
  const details = report('Not converted', '  looks and sounds', '      they are not converted yet');
  expect(read(details)[0]).toMatchObject({
    kind: 'Scenario',
    name: 'Looks and sounds',
    texts: ['They are not converted yet.'],
  });
});

test('a note only has the parts that say something, in their order', () => {
  const note: Note = {
    key: 'wall-pushes',
    chapter: 'bots',
    title: 'Walls that throw bots up',
    summary: 'Events do that now.',
    before: ['The walls lean.'],
    after: [],
    differences: ['Chance decides.'],
    changes: [],
  };
  expect(partsOf(note)).toEqual([
    { heading: 'In the original', texts: ['The walls lean.'], isOld: true },
    { heading: 'What to expect', texts: ['Chance decides.'], isOld: false },
  ]);
});

test('an empty report has nothing', () => {
  expect(read('')).toEqual([]);
});

test('sections, files and settings have a kind and a name', () => {
  const topics = [
    ['[Bot Profile] Pasu Bot, [Character Profile] Pasu -> A - Pasu Bot.bot', 'Bot', 'Pasu Bot'],
    ['[Character Profile] Player, InvinciblePlayer=true -> A.char', 'Character', 'Player'],
    ['[Map Data], MapScale=4.0 -> A - Wall.map with 27 blocks', 'Map', '27 blocks'],
    ['[Map Data], MapScale=4.0 -> 16 invisible walls', 'Map', '16 invisible walls'],
    ['[Map Data] 10 x TallTree', 'Map', '10 x TallTree'],
    ['[Aim Profile] 1 not used', 'Aim', '1 not used'],
    ['MIXED STRAFES 01.tds -> [Dodge Profile] MIXED STRAFES 01', 'Movement', 'MIXED STRAFES 01'],
    ['LG.char, DisablePlayerMovement?=true -> [Character Profile] LG', 'Character', 'LG'],
    ['AddedBots=target.bot -> BotNumber = 1', 'Bots', 'Which ones appear, and when'],
    [
      'Description=Fast, small, Tags=VT, Voltaic, Version=1',
      'Setting',
      'Description, Tags, Version',
    ],
  ];
  for (const [line, kind, name] of topics) {
    expect(read(report('Approximated', `  ${line}`))[0]).toMatchObject({ kind, name });
  }
});

test('something is only harmless if all of its reasons are', () => {
  const lines = [
    '  ScoreToWin=1000.0',
    '      it does not end runs in KovaaKs, so it has no effect',
  ];
  expect(read(report('Not converted', ...lines))[0].state).toBe('none');
  const more = [...lines, '      the points are lost'];
  expect(read(report('Not converted', ...more))[0].state).toBe('left');
});

test('things with the same reasons are one', () => {
  const reason = '      this helper is left out';
  const lines = [
    '  [Bot Profile] A',
    reason,
    '  [Bot Profile] B',
    reason,
    '  [Map Data] C',
    reason,
  ];
  const names = read(report('Not converted', ...lines)).map(({ name }) => name);
  expect(names).toEqual(['A, B', 'C']);
});

test('the same settings of both games stay apart', () => {
  const lines = ['  A=1 -> C = 1', '  B=1 -> C = 1'];
  expect(read(report('Converted', ...lines))).toHaveLength(2);
});

test('the converter still gives all reasons that count as harmless', async () => {
  const places = ['core/**/src/**/*.rs', 'constants/**/*.json'];
  const files = places.flatMap((place) => [...new Glob(place).scanSync(ROOT)]);
  const texts = await Promise.all(files.map((file) => Bun.file(`${ROOT}/${file}`).text()));
  const all = texts.join('\n');
  expect(HARMLESS.filter((part) => !all.includes(part))).toEqual([]);
});
