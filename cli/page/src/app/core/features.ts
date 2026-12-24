// The tables of docs/features.md, and what somebody looks for in them.

import type { State } from './report';

/** What becomes of a feature. A search has found the settings if it is searched. */
export type Result = Exclude<State, 'none'> | 'searched';

/** A feature of the games. The first of two is for KovaaKs, the second one for Aimbeast. */
export interface Feature {
  /** What it is called in each game. Names from files stand between backticks. */
  names: [string, string];
  /** What becomes of what each game has, or nothing if the game does not have it. */
  results: [Result | null, Result | null];
  /** How. Names from files stand between backticks. */
  how: string;
}

/** Features that belong together. */
export interface Section {
  /** What it is called. */
  title: string;
  /** What stands above the table, as HTML. */
  note: string;
  /** Its rows. */
  features: Feature[];
}

/** What somebody wants to see. */
export interface Wanted {
  /** The game of the original: 0 or 1. */
  from: 0 | 1;
  /** The only result to show, or nothing for all. */
  only: Result | null;
  /** Words that must be there. */
  words: string;
}

/** Returns the text of a feature that a search looks through. */
const textOf = ({ names, how }: Feature): string =>
  [...names, how].join(' ').replaceAll('`', '').toLowerCase();

/** Returns what somebody wants to see of each section. */
export function find(sections: Section[], { from, only, words }: Wanted): Section[] {
  const parts = words.toLowerCase().split(/\s+/);
  const fits = (feature: Feature): boolean => {
    const result = feature.results[from];
    if (!result || (only && result !== only)) return false;
    const text = textOf(feature);
    return parts.every((part) => text.includes(part));
  };
  return sections.map((section) => ({ ...section, features: section.features.filter(fits) }));
}

/** Counts how often each result is there for the original of a game. */
export function count(sections: Section[], from: 0 | 1): Record<Result, number> {
  const counts = { same: 0, close: 0, searched: 0, left: 0 };
  for (const { results } of sections.flatMap(({ features }) => features)) {
    const result = results[from];
    if (result) counts[result]++;
  }
  return counts;
}
