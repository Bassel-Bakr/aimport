// Reads the report of a conversion.

import type { Note } from './data';

/** What became of something. Something with no effect is left out, but changes nothing about how the scenario plays. */
export type State = 'left' | 'close' | 'same' | 'none';

/** Something in the report. */
export interface Remark {
  /** What became of it. */
  state: State;
  /** What kind of thing it is, such as a bot. */
  kind: string;
  /** Its name, or the names of all that are alike. */
  name: string;
  /** What is different and why, or what it is now if nothing is different. */
  texts: string[];
  /** Whether the texts only name what the conversion has. */
  isNew: boolean;
  /** The settings in the files. */
  files: string[];
}

/** What a remark is about. */
type Topic = Pick<Remark, 'kind' | 'name'>;

const STATES: Record<string, State> = {
  'Not converted': 'left',
  Approximated: 'close',
  Converted: 'same',
};
/** All states, with what is lost first. */
export const ORDER: State[] = ['left', 'close', 'same', 'none'];

/** Parts of the reasons for something that changes nothing about how a scenario plays. */
export const HARMLESS = [
  'it has no effect',
  'it does nothing, because',
  'it only describes the scenario',
  'it only lists characters that other settings name too',
  'it only moves a camera for spectators',
  'it only marks where other objects lead to',
  'it only changes the light or the sky',
  'nothing in the new scenario needs them',
  'the scenario is named after the new file',
  'names a scenario after its file',
  'AimPort treats every scenario as a challenge with a time limit',
];

const SECTIONS: Record<string, string> = {
  'Bot Profile': 'Bot',
  'Character Profile': 'Character',
  'Dodge Profile': 'Movement',
  'Weapon Profile': 'Weapon',
  'Bot Rotation Profile': 'Bots',
  'Map Data': 'Map',
};
const ENDINGS: Record<string, string> = {
  bot: 'Bot',
  char: 'Character',
  lmp: 'Movement',
  tds: 'Movement',
  weap: 'Weapon',
  map: 'Map',
};
const ARROW = ' -> ';

/** A part of a note with its heading. */
export interface Part {
  /** The heading. */
  heading: string;
  /** What it says. */
  texts: string[];
  /** Whether it is about the original, so that its settings are those of that game. */
  isOld: boolean;
}

/** Returns the parts of a note that say something, in the order in which somebody reads them. */
export function partsOf({ before, after, differences, changes }: Note): Part[] {
  const parts = [
    { heading: 'In the original', texts: before, isOld: true },
    { heading: 'After the conversion', texts: after, isOld: false },
    { heading: 'What to expect', texts: differences, isOld: false },
    { heading: 'If you change it', texts: changes, isOld: false },
  ];
  return parts.filter(({ texts }) => texts.length);
}

/** Makes a sentence of a reason. */
const sentence = (text: string): string => `${text[0].toUpperCase()}${text.slice(1)}.`;

/** Tells whether a reason says that nothing is lost. */
const isHarmless = (reason: string): boolean => HARMLESS.some((part) => reason.includes(part));

/** Returns what the new map has, or the name of its file if the report says no more. */
const mapOf = (target: string): string =>
  target.replace(/^.*\.map with |^\[Map Data\] /, '') || 'The map';

/** Returns what the source of a remark is about: a section of a file, a file, some settings, or everything. */
function topicOf(source: string, target: string): Topic {
  const section = /^\[([^\]]+)\] ?(.*?)(?=, \[|, [A-Z][\w? ]*=|$)/.exec(source);
  if (section) {
    const kind = SECTIONS[section[1]] ?? section[1].replace(/ Profile$/, '');
    return { kind, name: section[2] || (kind === 'Map' ? mapOf(target) : section[1]) };
  }
  const file = /^([^=]+?)\.(bot|char|weap|lmp|tds|map)(?=,|$)/.exec(source);
  if (file) return { kind: ENDINGS[file[2]], name: file[1] };
  if (/^(AddedBots|Bots)=/.test(source)) {
    return { kind: 'Bots', name: 'Which ones appear, and when' };
  }
  const keys = [...source.matchAll(/(?:^|, )([A-Z][\w? ]*)=/g)].map(([, key]) => key);
  if (keys.length) return { kind: 'Setting', name: keys.join(', ') };
  return { kind: 'Scenario', name: `${source[0].toUpperCase()}${source.slice(1)}` };
}

/** Makes a remark of a line and the reasons below it. */
function remarkOf(state: State, line: string, reasons: string[]): Remark {
  const [source, target = ''] = line.split(ARROW);
  return {
    ...topicOf(source, target),
    state: reasons.length && reasons.every(isHarmless) ? 'none' : state,
    isNew: !reasons.length,
    texts: reasons.length ? reasons.map(sentence) : target ? [target] : [],
    files: [line.replace(ARROW, ' → ')],
  };
}

/** Joins remarks of the same kind that have the same reasons. Those that are the same in both games have none. */
function join(remarks: Remark[]): Remark[] {
  const known = new Map<string, Remark>();
  for (const remark of remarks) {
    const { state, kind, name, texts, files } = remark;
    const key = JSON.stringify([state, kind, texts, state === 'same' && files]);
    const old = known.get(key);
    if (!old) known.set(key, remark);
    else {
      const names = new Set([...old.name.split(', '), name]);
      known.set(key, { ...old, name: [...names].join(', '), files: [...old.files, ...files] });
    }
  }
  return [...known.values()];
}

/** Reads a report, with what is lost first. */
export function read(report: string): Remark[] {
  const found: { state: State; line: string; reasons: string[] }[] = [];
  let state: State = 'same';
  for (const line of report.split('\n')) {
    if (/^\S.*:$/.test(line)) state = STATES[line.slice(0, -1)] ?? 'left';
    else if (/^ {2}\S/.test(line)) found.push({ state, line: line.trim(), reasons: [] });
    else if (/^ {3,}\S/.test(line)) found.at(-1)?.reasons.push(line.trim());
  }
  const remarks = join(found.map((it) => remarkOf(it.state, it.line, it.reasons)));
  return ORDER.flatMap((it) => remarks.filter((remark) => remark.state === it));
}
