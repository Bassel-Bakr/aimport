// The settings of both games (docs/app.md), and their names in a text.

/** Stands in place of a name in the editor of a game that does not exist or is not known. */
const NOTHING = '–';
/** Stands between what the original has and what the conversion has. */
const ARROW = ' → ';

/** A setting of a game, or several that the game shows as one. */
export interface Setting {
  /** The game that has it. */
  game: string;
  /** Its names in the files. */
  keys: string[];
  /** Its name in the editor of the game. */
  name: string;
  /** What it does. */
  text: string;
  /** Whether it can change how bots move. */
  moves: boolean;
}

/** Settings that belong together. */
export interface Group {
  /** The game that has them. */
  game: string;
  /** What they are about. */
  title: string;
  /** The settings. */
  settings: Setting[];
}

/** All settings by their places, such as `KovaaKs/ScorePerKill`. */
export type Known = ReadonlyMap<string, Setting>;

/** A part of a text. */
export interface Piece {
  /** What it says. */
  text: string;
  /** Whether it is a name from a file. */
  isCode: boolean;
  /** The place of the setting that it names, or nothing. */
  place: string | null;
}

/** Returns the settings by their places. */
export const byPlace = (groups: Group[]): Known =>
  new Map(
    groups
      .flatMap(({ settings }) => settings)
      .flatMap((it) => it.keys.map((key) => [`${it.game}/${key}`, it] as const)),
  );

/** What stood before the place of a setting in older links. */
const OLD = '#setting/';

/** Returns the end of the address that opens the page of the settings at one of them. It leaves out the question mark at the end of a name. */
export const addressOf = (place: string): string =>
  `#${place.replace(/\?$/, '').split('/').map(encodeURIComponent).join('/')}`;

/** Returns the place of the setting that an address opens, or nothing. Of two names that only differ by a question mark, it is the one
 * without. */
export function placeOf(hash: string, known: Known): string | null {
  const wanted = hash.replace(OLD, '#').replace(/(\?|%3F)$/i, '');
  const places = [...known.keys()].filter((place) => addressOf(place) === wanted);
  return places.find((place) => !place.endsWith('?')) ?? places[0] ?? null;
}

/** Returns the name of a setting in its game and what it does, below each other. */
export const tipOf = ({ name, text }: Setting): string =>
  `${name === NOTHING ? 'No known name in the game' : name}\n${text}`;

/** Tells whether a word is written like a setting and not like an ordinary word. */
const isKey = (word: string, after: string): boolean =>
  /[a-z\d][A-Z]|[A-Z]{2}[a-z]|\?$/.test(word) || /^ ?=/.test(after);

/** Finds the names of settings in a text. What stands behind an arrow belongs to the other game first. */
export function split(text: string, games: readonly string[], known: Known): Piece[] {
  const pieces: Piece[] = [];
  const arrow = text.includes(ARROW) ? text.indexOf(ARROW) : text.length;
  let end = 0;
  for (const found of text.matchAll(/`([^`]+)`|\b[A-Z]\w*\??/g)) {
    const [whole, code] = found;
    const word = code ?? whole;
    const after = text.slice(found.index + whole.length);
    const order = found.index > arrow ? games.toReversed() : games;
    const place = order.map((game) => `${game}/${word}`).find((it) => known.has(it)) ?? null;
    if (!code && !(place && isKey(word, after))) continue;
    if (found.index > end) {
      pieces.push({ text: text.slice(end, found.index), isCode: false, place: null });
    }
    pieces.push({ text: word, isCode: true, place });
    end = found.index + whole.length;
  }
  if (end < text.length) pieces.push({ text: text.slice(end), isCode: false, place: null });
  return pieces;
}

/** Returns the settings that have all words in one of their names or in their text. */
export function seek(groups: Group[], words: string): Group[] {
  const parts = words.toLowerCase().split(/\s+/);
  const fits = ({ keys, name, text }: Setting): boolean => {
    const all = [...keys, name, text].join(' ').toLowerCase();
    return parts.every((part) => all.includes(part));
  };
  return groups.map((group) => ({ ...group, settings: group.settings.filter(fits) }));
}
