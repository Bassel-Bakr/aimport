// Turns the texts for the help of the page into code (docs/web.md).

import type { Feature, Result, Section } from './src/app/core/features';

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

/** Turns the text of a cell into HTML, without a paragraph around it. */
const inline = (text: string): string =>
  Bun.markdown
    .html(text)
    .trim()
    .replace(/^<p>/, '')
    .replace(/<\/p>$/, '');

/** Reads a row of a table. */
function feature(line: string): Feature {
  const cells = line.split('|').slice(1, -1);
  const [first, second, there, back, how] = cells.map((cell) => cell.trim());
  if (cells.length !== 5 || !(there in RESULTS) || !(back in RESULTS)) {
    throw new Error(`docs/features.md has a row that the page cannot show: ${line}`);
  }
  return {
    names: [inline(first), inline(second)],
    results: [RESULTS[there], RESULTS[back]],
    how: inline(how),
  };
}

/** Reads a part of the features, with the rows of its table if it has one. */
function section(text: string): Section {
  const [title, ...lines] = text.split(/\r?\n/);
  const rows = lines.filter((line) => line.startsWith('|')).slice(2);
  const rest = lines.filter((line) => !line.startsWith('|')).join('\n');
  return { title: title.trim(), note: Bun.markdown.html(rest), features: rows.map(feature) };
}

const [about, features] = await Promise.all(
  ['about.md', 'features.md'].map((file) => Bun.file(`${DOCS}/${file}`).text()),
);
const [intro, ...parts] = features.split(/^## /m);
const sections = parts.map(section);
const code = `// Written by help.ts.

import type { Section } from './features';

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
`;
await Bun.write(TARGET, code);
