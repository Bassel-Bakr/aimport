// What each version changed, from CHANGELOG.md.

/** What changes are. "close" says how much conversions are like their originals, "again" which are worth another one. */
export type Kind = 'close' | 'new' | 'better' | 'fixed' | 'again';

/** All changes of one kind in a version. */
export interface Changes {
  /** What they are. */
  kind: Kind;
  /** What each of them does for players. Names between backticks are settings. */
  texts: string[];
}

/** A version. */
export interface Release {
  /** Its number. */
  version: string;
  /** The day on which it came out, as people write it. */
  date: string;
  /** What it changed. */
  changes: Changes[];
}

/** How a kind of change looks. */
interface Look {
  /** Its name. */
  name: string;
  /** Its icon. */
  icon: string;
}

/** The looks of all kinds of changes. */
export const KINDS: Record<Kind, Look> = {
  close: { name: 'How close', icon: 'icon-[lucide--gauge]' },
  new: { name: 'New', icon: 'icon-[lucide--plus]' },
  better: { name: 'Better', icon: 'icon-[lucide--trending-up]' },
  fixed: { name: 'Fixed', icon: 'icon-[lucide--wrench]' },
  again: { name: 'Convert again', icon: 'icon-[lucide--refresh-cw]' },
};
