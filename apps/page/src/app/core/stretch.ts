// A stretch of the time in the pictures, whose movement can be exported (docs/app.md).

import type { Scene } from './data';
import { JUMP, PARTS, momentOf } from './tracks';
import { clamp, length, minus } from './vectors';

/** A stretch, from its start to its end in seconds. */
export type Stretch = [start: number, end: number];

/** Seconds that the pictures show. */
export const TIME = 60;

const SHORTEST = 0.5;
const USUAL = 5;

/** A bot that somebody can choose. */
export interface Choice {
  /** The number of its place among the bots that are there at the same time. */
  slot: number;
  /** Its name. */
  name: string;
}

/** Rounds a time to what the numbers show. */
const round = (time: number): number => Math.round(time * 10) / 10;

/** Returns a stretch around a time. */
export function around(time: number): Stretch {
  const start = round(clamp(time - USUAL / 2, 0, TIME - USUAL));
  return [start, start + USUAL];
}

/** Moves the start or the end of a stretch, but never past the other one. */
export function moved([start, end]: Stretch, side: number, time: number): Stretch {
  return side
    ? [start, round(clamp(time, start + SHORTEST, TIME))]
    : [round(clamp(time, 0, end - SHORTEST)), end];
}

/** Returns a time that goes on at the start after the end of the stretch, or of the whole time. */
export function looped(time: number, stretch: Stretch | null): number {
  const [start, end] = stretch ?? [0, TIME];
  return time >= start && time < end ? time : start;
}

/** Returns the first moment of a stretch in which a bot is in a track, if it is there for longer than that and not somewhere else right after it. */
function firstOf(track: number[], rate: number, [start, end]: Stretch): number | undefined {
  const last = Math.min(Math.floor(end * rate), track.length / PARTS);
  for (let index = Math.floor(start * rate); index < last - 1; index++) {
    const now = momentOf(track, index);
    if (now.kind < 0) continue;
    const next = momentOf(track, index + 1);
    const goesOn = next.kind === now.kind && length(minus(next.place, now.place)) <= JUMP;
    return goesOn ? index : undefined;
  }
  return undefined;
}

/** Lists the bots that are there at any time of a stretch. Those with the same name get a number. */
export function present(scene: Scene, stretch: Stretch): Choice[] {
  const bots = scene.tracks.flatMap((track, slot) => {
    const first = firstOf(track, scene.rate, stretch);
    return first === undefined
      ? []
      : [{ slot, name: scene.bots[momentOf(track, first).kind].name }];
  });
  const isAlone = (name: string) => bots.filter((bot) => bot.name === name).length === 1;
  return bots.map(({ slot, name }) => ({
    slot,
    name: isAlone(name) ? name : `${name}, place ${slot + 1}`,
  }));
}
