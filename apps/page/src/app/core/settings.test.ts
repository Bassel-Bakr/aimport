// Tests for the settings of the games.

import { expect, test } from 'bun:test';

import { GROUPS } from './pages.gen';
import { addressOf, byPlace, placeOf, seek, split, tipOf } from './settings';

const GAMES = ['KovaaKs', 'Aimbeast'];
const KNOWN = byPlace(GROUPS);

/** Returns the places of all settings that a text names. */
const places = (text: string, games = GAMES): string[] =>
  split(text, games, KNOWN).flatMap(({ place }) => place ?? []);

/** Returns the names in the files of all settings that somebody finds. */
const found = (words: string): string[] =>
  seek(GROUPS, words).flatMap(({ settings }) => settings.flatMap(({ keys }) => keys));

test('a text keeps every letter except for the backticks', () => {
  const text = 'It has no effect without ScorePerDamage, and `Cube` stays.';
  const pieces = split(text, GAMES, KNOWN);
  expect(pieces.map((piece) => piece.text).join('')).toBe(text.replaceAll('`', ''));
  expect(pieces.filter(({ isCode }) => isCode).map((piece) => piece.text)).toEqual([
    'ScorePerDamage',
    'Cube',
  ]);
});

/** Returns the first line of the tip of a setting. */
const tip = (place: string): string => tipOf(KNOWN.get(place)!).split('\n')[0];

test('ordinary words are no settings', () => {
  expect(places('Bots of KovaaKs have no Health on this Map.')).toEqual([]);
  expect(places('Bots=a.bot, Map = b')).toEqual(['Aimbeast/Bots', 'Aimbeast/Map']);
});

test('a name that both games have belongs to the right one', () => {
  expect(places('ScorePerKill=1 → ScorePerKill = 1')).toEqual([
    'KovaaKs/ScorePerKill',
    'Aimbeast/ScorePerKill',
  ]);
  expect(places('`ScorePerKill`', ['Aimbeast'])).toEqual(['Aimbeast/ScorePerKill']);
});

test('an address leads to its setting', () => {
  for (const place of KNOWN.keys()) {
    expect(placeOf(addressOf(place), KNOWN)).toBe(place);
    expect(addressOf(place)).not.toContain('%3F');
  }
  for (const end of ['', '?', '%3F'])
    expect(placeOf(`#Aimbeast/OnlyHeadshot${end}`, KNOWN)).toBe('Aimbeast/OnlyHeadshot?');
  expect(placeOf('#Aimbeast/KillLimit', KNOWN)).toBe('Aimbeast/KillLimit');
  expect(placeOf('#Aimbeast/KillLimit?', KNOWN)).toBe('Aimbeast/KillLimit?');
  expect(placeOf('#setting/KovaaKs/ScorePerKill', KNOWN)).toBe('KovaaKs/ScorePerKill');
  expect(placeOf('#setting/KovaaKs/%', KNOWN)).toBeNull();
  expect(placeOf('', KNOWN)).toBeNull();
});

test('both names find a setting', () => {
  expect(found('scoreperkill')).toContain('ScorePerKill');
  expect(found('bullets per click')).toEqual(['ShotsPerClick']);
  expect(found('ShotsPerClick')).toEqual(['ShotsPerClick']);
});

test('a tip has the name in the game first', () => {
  expect(tip('KovaaKs/ScorePerTime')).toBe('Score per... Time Left');
  expect(tip('KovaaKs/BotTeams')).toBe('No known name in the game');
});
