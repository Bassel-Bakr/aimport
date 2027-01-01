// Turns the texts for the help of the page into code (docs/web.md).

import { basename } from 'node:path';

import type { Feature, Result, Section } from './src/app/core/features';
import type { Changes, Kind, Release } from './src/app/core/releases';
import { type Group, type Setting, byPlace } from './src/app/core/settings';

const ROOT = `${import.meta.dir}/../..`;
const DOCS = `${ROOT}/docs`;
const TRAINERS = `${ROOT}/core/trainers`;
const TARGET = `${import.meta.dir}/src/app/core/pages.gen.ts`;
const NOTHING = '–';
const RESULTS: Record<string, Result | null> = {
  Same: 'same',
  Close: 'close',
  Searched: 'searched',
  'Left out': 'left',
  [NOTHING]: null,
};
const KINDS: Record<string, Kind> = {
  'How close': 'close',
  New: 'new',
  Better: 'better',
  Fixed: 'fixed',
  'Convert again': 'again',
};
/** The parts of the editor of each game, in the order of the page. */
const EDITORS: Record<string, string[]> = {
  KovaaKs: [
    'Scenario',
    'Score',
    'Adaptive difficulty',
    'Display',
    'Description',
    'Character',
    'Bot',
    'Dodge profile',
    'Aim profile',
    'Ability',
    'Weapon',
  ],
  Aimbeast: [
    'Scenario',
    'Score',
    'Spawns',
    'Characters and bots',
    'Movement profile',
    'Weapon',
    'Map',
  ],
};
/** What stands above the settings. */
const ABOVE = `What the settings of both games are called and what they do. Each has a name in the files, which the
report uses, and most have another one in the editor of the game. A name with a heading in front of it, such as "Score per...
Kill", is the label "Kill" below the heading "Score per...". \`–\` means that the editor has no name for it, or that we do
not know it. \`#\` stands for a number.`;
/** The parts of the neutral scenario that decide how bots move (docs/builder.md). */
const MOVES =
  /\b(bot\.(patterns|pattern_time|patterns_in_order|approach|dash|boost)|character\.movement|time_scale)\b/;
const DAY = new Intl.DateTimeFormat('en-GB', { dateStyle: 'long', timeZone: 'UTC' });

/** What the page shows of the file of a setting. */
interface Prop {
  /** The game that has the setting. */
  game: string;
  /** The part of the editor that has it. */
  title: string;
  /** Its name in the files of the game. */
  key: string;
  /** Its name in the editor, or `–`. */
  label: string;
  /** What it does. */
  text: string;
  /** Whether it can change how bots move. */
  moves: boolean;
}

/** Returns the cells of a row. */
const cellsOf = (line: string): string[] =>
  line
    .split('|')
    .slice(1, -1)
    .map((cell) => cell.trim());

/** Returns the rows of the table in a part of a text. */
const rowsOf = (lines: string[]): string[] => lines.filter((line) => line.startsWith('|')).slice(2);

/** Lets the links of a text open in a new tab. */
const outside = (html: string): string =>
  html.replaceAll('<a href="https:', '<a target="_blank" rel="noopener" href="https:');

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

/** Reads the file of a setting (docs/app.md). */
async function prop(game: string, path: string): Promise<Prop> {
  const [before, head = '', text = ''] = (await Bun.file(path).text()).split(/^---\r?\n/m);
  const field = (name: string): string =>
    new RegExp(`^${name}:(.*)$`, 'm').exec(head)?.[1].trim() ?? '';
  const key = field('name') || basename(path, '.md');
  const [label, title] = [field('label'), field('section')];
  if (before || !label || !text.trim() || !EDITORS[game].includes(title)) {
    throw new Error(`${path} is no setting that the page can show`);
  }
  return { game, title, key, label, text: text.trim(), moves: MOVES.test(field('scenario')) };
}

/** Reads all settings of a game. */
async function propsOf(game: string): Promise<Prop[]> {
  const files = new Bun.Glob(`${game.toLowerCase()}/src/*/props/*.md`);
  const paths = await Array.fromAsync(files.scan({ cwd: TRAINERS, absolute: true }));
  return Promise.all(paths.map((path) => prop(game, path)));
}

/** Compares two texts by their letters. Then a missing name (`–`) is the last one. */
const compare = (one: string, other: string): number => Number(one > other) - Number(one < other);

/** Returns the settings of a part of the editor. Those with the same name and text are one. */
function group(props: Prop[], game: string, title: string): Group {
  const own = props
    .filter((it) => it.title === title)
    .toSorted((one, other) => compare(one.label, other.label) || compare(one.key, other.key));
  const same = Map.groupBy(own, ({ label, text }) => `${label}\n${text}`);
  const settings = [...same.values()].map((all): Setting => {
    const [{ label, text }] = all;
    const moves = all.some((it) => it.moves);
    return { game, keys: all.map(({ key }) => key), name: label, text, moves };
  });
  return { game, title, settings };
}

/** Returns the settings of a game in the order of its editor. */
async function groupsOf(game: string): Promise<Group[]> {
  const props = await propsOf(game);
  return EDITORS[game].map((title) => group(props, game, title));
}

/** Stops if a game has a setting twice. */
function check(groups: Group[]): void {
  const count = groups.flatMap(({ settings }) => settings.flatMap(({ keys }) => keys)).length;
  if (byPlace(groups).size !== count) throw new Error('a game has two files for a setting');
}

/** Leaves out the marks of Markdown. */
const plain = (item: string): string =>
  item
    .replace(/\*\*|`/g, '')
    .replace(/\s+/g, ' ')
    .trim();

/** Reads the changes of one kind. The page shows them as plain text, so the marks of Markdown are left out. */
function changes(text: string): Changes {
  const [title, ...lines] = text.split(/\r?\n/);
  const kind = KINDS[title.trim()];
  const [, ...items] = lines.join('\n').split(/^- /m);
  if (!kind || !items.length) {
    throw new Error(`CHANGELOG.md has a part that the page cannot show: ${title}`);
  }
  return { kind, texts: items.map(plain) };
}

/** Reads a version of the changelog. Its title ends with the day. */
function release(text: string): Release {
  const [head, ...parts] = text.split(/^### /m);
  const [version, day] = head.trim().split(` ${NOTHING} `);
  return { version, date: DAY.format(new Date(day)), changes: parts.map(changes) };
}

/** Stops if the newest version has no notes. */
function checkNewest([newest]: Release[], cargo: string): void {
  const version = /^version = "(.+)"/m.exec(cargo)?.[1];
  if (newest.version !== version) throw new Error(`CHANGELOG.md does not begin with ${version}`);
}

const [about, features, credits] = await Promise.all(
  ['about.md', 'features.md', 'credits.md'].map((file) => Bun.file(`${DOCS}/${file}`).text()),
);
const [intro, ...parts] = features.split(/^## /m);
const sections = parts.map(section);
const groups = (await Promise.all(Object.keys(EDITORS).map(groupsOf))).flat();
check(groups);
const [log, cargo] = await Promise.all(
  ['CHANGELOG.md', 'Cargo.toml'].map((file) => Bun.file(`${ROOT}/${file}`).text()),
);
const releases = log.split(/^## /m).slice(1).map(release);
checkNewest(releases, cargo);
const code = `// Written by help.ts.

import type { Section } from './features';
import type { Release } from './releases';
import type { Group } from './settings';

/** The text about AimPort, as HTML. */
export const ABOUT: string = ${JSON.stringify(Bun.markdown.html(about))};

/** The people who helped and the software in the app, as HTML. */
export const CREDITS: string = ${JSON.stringify(outside(Bun.markdown.html(credits)))};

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
export const NOTE: string = ${JSON.stringify(Bun.markdown.html(ABOVE))};

/** The settings of both games. */
export const GROUPS: Group[] = ${JSON.stringify(groups, null, 2)};

/** All versions with their changes, the newest one first. */
export const RELEASES: Release[] = ${JSON.stringify(releases, null, 2)};
`;
const target = Bun.file(TARGET);
const before = (await target.exists()) ? await target.text() : '';
if (before !== code) await Bun.write(TARGET, code);
