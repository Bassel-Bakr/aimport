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
  leap: {
    title: 'Shoot to leap',
    reason: 'In Aimbeast, your own shots never push you, and no scenario can bind a key.',
    on: 'Bind Jump and Leap / Blink to the left mouse button once, in the settings of Aimbeast. Then your shots throw you, as in KovaaKs.',
    off: 'The jump key throws you. The files are the same either way.',
  },
  pit: {
    title: 'Let the player stand in a pit',
    reason: 'Every Aimbeast player is 170 cm tall, so your eyes would be higher than in KovaaKs.',
    on: 'The floor gets a hole at your feet, and you see everything from the right height. You only notice the pit if you look straight down.',
    off: 'The floor stays closed, and you see everything from too high up.',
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
