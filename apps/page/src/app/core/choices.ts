// What somebody can choose for a conversion, in words (docs/porting-followup.md, C-123).

/** A choice that makes a difference for a conversion. */
export interface Offer {
  /** Its short name. */
  key: string;
  /** Whether it is ticked. */
  is_on: boolean;
  /** Whether it is recommended to tick it. */
  is_recommended: boolean;
}

/** What a choice says. */
export interface Words {
  /** What it does. */
  title: string;
  /** Why the conversion cannot be the same. */
  reason: string;
  /** What happens with it. */
  on: string;
  /** What happens without it. */
  off: string;
}

/** The words of all choices, by their short names. */
export const WORDS: Partial<Record<string, Words>> = {
  carried: {
    title: 'Carry me along',
    reason: 'In Aimbeast, nobody can fly.',
    on: 'You move ahead without a key and only turn the view, as in KovaaKs.',
    off: 'You hold W yourself, so you can also slow down and stop.',
  },
  touch: {
    title: 'Walk into bots',
    reason: 'An Aimbeast scenario cannot put the camera above you.',
    on: 'You walk and touch bots, as in KovaaKs. Put the camera above you with the third-person key and the settings of the game.',
    off: 'You float where the camera was. Look down and shoot the bots.',
  },
  doors: {
    title: 'Keep doors shut until everyone in front is dead',
    reason: 'In Aimbeast, nothing can react to the death of one certain bot.',
    on: 'Each door opens once all bots in front of it are dead, not only the guards.',
    off: 'All doors are open from the start.',
  },
  leap: {
    title: 'Shoot to leap',
    reason: 'In Aimbeast, your own shots never push you, and no scenario can bind a key.',
    on: 'Bind Jump and Leap / Blink to the left mouse button once, in the settings of Aimbeast. Then your shots throw you, as in KovaaKs.',
    off: 'The jump key throws you. The files are the same either way.',
  },
  recordings: {
    title: 'Let bots repeat the recording',
    reason: 'Its bots repeat recorded movement.',
    on: 'They repeat it, but don’t turn around at walls. You get a second file, .bin, which has to stay next to the scenario.',
    off: 'They move at random with similar times.',
  },
};

/** Tells whether somebody ticked a choice of a conversion. */
export const isTicked = (offers: Offer[], key: string): boolean =>
  offers.some((offer) => offer.key === key && offer.is_on);
