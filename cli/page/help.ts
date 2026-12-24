// Turns the texts for the help of the page into code (docs/web.md).

import type { Feature, Result, Section } from './src/app/core/features';
import { type Group, type Setting, byPlace } from './src/app/core/settings';

const DOCS = `${import.meta.dir}/../../docs`;
const TARGET = `${import.meta.dir}/src/app/core/pages.gen.ts`;
const NOTHING = '–';
const RESULTS: Record<string, Result | null> = {
  Same: 'same',
  Close: 'close',
  Searched: 'searched',
  'Left out': 'left',
  [NOTHING]: null,
};

/** Returns the cells of a row. */
const cellsOf = (line: string): string[] =>
  line
    .split('|')
    .slice(1, -1)
    .map((cell) => cell.trim());

/** Returns the rows of the table in a part of a text. */
const rowsOf = (lines: string[]): string[] => lines.filter((line) => line.startsWith('|')).slice(2);

/** Reads a row of the features. */
function feature(line: string): Feature {
  const cells = cellsOf(line);
  const [first, second, there, back, how] = cells;
  if (cells.length !== 5 || !(there in RESULTS) || !(back in RESULTS)) {
    throw new Error(`docs/features.md has a row that the page cannot show: ${line}`);
  }
  return {
    names: [first, second],
    results: [RESULTS[there], RESULTS[back]],
    how,
  };
}

/** Reads a part of the features, with the rows of its table if it has one. */
function section(text: string): Section {
  const [title, ...lines] = text.split(/\r?\n/);
  const rest = lines.filter((line) => !line.startsWith('|')).join('\n');
  return {
    title: title.trim(),
    note: Bun.markdown.html(rest),
    features: rowsOf(lines).map(feature),
  };
}

/** Reads a row of the settings. */
function setting(game: string, line: string): Setting {
  const cells = cellsOf(line);
  const [files, name, text] = cells;
  const keys = [...files.matchAll(/`([^`]+)`/g)].map(([, key]) => key);
  if (cells.length !== 3 || !keys.length || !name || !text) {
    throw new Error(`docs/settings.md has a row that the page cannot show: ${line}`);
  }
  return { game, keys, name, text };
}

/** Reads a part of the settings. Its title starts with the game. */
function group(text: string): Group {
  const [head, ...lines] = text.split(/\r?\n/);
  const [game, title] = head.trim().split(': ');
  return { game, title, settings: rowsOf(lines).map((line) => setting(game, line)) };
}

/** Stops if a game has a setting twice. */
function check(groups: Group[]): void {
  const count = groups.flatMap(({ settings }) => settings.flatMap(({ keys }) => keys)).length;
  if (byPlace(groups).size !== count) throw new Error('docs/settings.md has a setting twice');
}

const [about, features, settings] = await Promise.all(
  ['about.md', 'features.md', 'settings.md'].map((file) => Bun.file(`${DOCS}/${file}`).text()),
);
const [intro, ...parts] = features.split(/^## /m);
const sections = parts.map(section);
const [note, ...kinds] = settings.split(/^## /m);
const groups = kinds.map(group);
check(groups);
const code = `// Written by help.ts.

import type { Section } from './features';
import type { Group } from './settings';

/** The text about AimPort, as HTML. */
export const ABOUT: string = ${JSON.stringify(Bun.markdown.html(about))};

/** What stands above the tables of features, as HTML. */
export const INTRO: string = ${JSON.stringify(Bun.markdown.html(intro.replace(/^# .*/, '')))};

/** The tables of features. */
export const SECTIONS: Section[] = ${JSON.stringify(
  sections.filter((it) => it.features.length),
  null,
  2,
)};

/** What stands below the tables. */
export const ENDS: Section[] = ${JSON.stringify(
  sections.filter((it) => !it.features.length),
  null,
  2,
)};

/** What stands above the settings, as HTML. */
export const NOTE: string = ${JSON.stringify(Bun.markdown.html(note.replace(/^# .*/, '')))};

/** The settings of both games. */
export const GROUPS: Group[] = ${JSON.stringify(groups, null, 2)};
`;
await Bun.write(TARGET, code);
