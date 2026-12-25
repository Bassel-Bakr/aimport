// The panels of the editor and where they are (docs/builder.md).

import { clamp } from './vectors';

/** A side of the page. */
export type Side = 'left' | 'right';

/** A panel of the editor. */
export type PanelId =
  | 'save'
  | 'about'
  | 'map'
  | 'points'
  | 'scenario'
  | 'player'
  | 'weapon'
  | 'bot'
  | 'movement'
  | 'other'
  | 'unused';

/** The panels of each side, from top to bottom. */
export type Places = Record<Side, PanelId[]>;

/** Where somebody drops a panel: in front of another one, or at the end. */
export interface Drop {
  /** The panel. */
  id: PanelId;
  /** The side that gets it. */
  side: Side;
  /** The panel that comes after it, or nothing at the end. */
  before: PanelId | null;
}

/** What each panel is called, and its icon. */
export const PANELS: Record<PanelId, { name: string; icon: string }> = {
  save: { name: 'Name and save', icon: 'icon-[lucide--save]' },
  about: { name: 'Description', icon: 'icon-[lucide--text-align-start]' },
  map: { name: 'Map', icon: 'icon-[lucide--box]' },
  points: { name: 'Spawns and shapes', icon: 'icon-[lucide--hexagon]' },
  scenario: { name: 'Scenario', icon: 'icon-[lucide--sliders-horizontal]' },
  player: { name: 'Player', icon: 'icon-[lucide--user]' },
  weapon: { name: 'Weapon', icon: 'icon-[lucide--crosshair]' },
  bot: { name: 'Bots', icon: 'icon-[lucide--bot]' },
  movement: { name: 'Movement', icon: 'icon-[lucide--move]' },
  other: { name: 'Other', icon: 'icon-[lucide--file-text]' },
  unused: { name: 'Not used', icon: 'icon-[lucide--archive]' },
};

/** Where the panels are at first. */
export const FIRST: Places = { left: Object.keys(PANELS) as PanelId[], right: [] };

/** The narrowest and the widest side in pixels, and the width below which it closes. */
export const WIDTHS = { least: 272, most: 720, closing: 180 };

/** Returns a width that a side can have. */
export const widthOf = (wanted: number): number =>
  Math.round(clamp(wanted, WIDTHS.least, WIDTHS.most));

/** Returns the panels among some values, each of them once. */
const panelsIn = (value: unknown): PanelId[] =>
  Array.isArray(value) ? [...new Set(value as PanelId[])].filter((id) => id in PANELS) : [];

/** Reads where the panels are. Those that are missing, such as new ones, come after the one that is before them at first. */
export function placesOf(value: unknown): Places {
  const { left, right } = (value ?? {}) as Partial<Record<Side, unknown>>;
  const known = panelsIn(left);
  const places: Places = {
    left: known,
    right: panelsIn(right).filter((id) => !known.includes(id)),
  };
  FIRST.left.forEach((id, i) => {
    if (places.left.includes(id) || places.right.includes(id)) return;
    const at = i ? places.left.indexOf(FIRST.left[i - 1]) + 1 || places.left.length : 0;
    places.left.splice(at, 0, id);
  });
  return places;
}

/** Returns the panels after one was dropped. */
export function dropped(places: Places, { id, side, before }: Drop): Places {
  const without = {
    left: places.left.filter((it) => it !== id),
    right: places.right.filter((it) => it !== id),
  };
  const at = before === null ? -1 : without[side].indexOf(before);
  const target = without[side];
  return { ...without, [side]: target.toSpliced(at < 0 ? target.length : at, 0, id) };
}

/**
 * Returns where a panel goes with an arrow key: over the next one that is there, or to the other side. Panels for which
 * the copy has nothing do not count.
 */
export function nudged(places: Places, id: PanelId, key: string, there: PanelId[]): Drop | null {
  const side: Side = places.left.includes(id) ? 'left' : 'right';
  const seen = places[side].filter((it) => it === id || there.includes(it));
  const at = seen.indexOf(id);
  if (key === 'ArrowUp') return at ? { id, side, before: seen[at - 1] } : null;
  if (key === 'ArrowDown') {
    return at + 1 < seen.length ? { id, side, before: seen[at + 2] ?? null } : null;
  }
  const target = { ArrowLeft: 'left', ArrowRight: 'right' }[key] as Side | undefined;
  return target && target !== side ? { id, side: target, before: null } : null;
}

/** Tells whether all panels are where they are at first. */
export const isUsual = ({ left, right }: Places): boolean =>
  !right.length && left.every((id, i) => id === FIRST.left[i]);
