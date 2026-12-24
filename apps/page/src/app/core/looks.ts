// How the page shows what becomes of things.

import type { Result } from './features';
import type { State } from './report';

/** The looks of a result. */
export interface Look {
  /** Its name. */
  name: string;
  /** Its icon. */
  icon: string;
  /** Its colour. */
  colour: string;
}

/** The looks of all results. The report and the help share them. */
export const LOOKS: Record<State | Result, Look> = {
  left: { name: 'Left out', icon: 'icon-[lucide--circle-x]', colour: 'text-lost' },
  close: { name: 'Close', icon: 'icon-[lucide--equal-approximately]', colour: 'text-close' },
  searched: { name: 'Searched', icon: 'icon-[lucide--scan-search]', colour: 'text-searched' },
  same: { name: 'Same', icon: 'icon-[lucide--circle-check]', colour: 'text-same' },
  none: { name: 'No effect', icon: 'icon-[lucide--circle-minus]', colour: 'text-muted-foreground' },
};
