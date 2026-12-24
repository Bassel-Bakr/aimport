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

/** Tells whether the same bot is in a track for a whole stretch, without a jump to another place. */
function isThere(track: number[], rate: number, [start, end]: Stretch): boolean {
  const last = Math.min(Math.floor(end * rate), track.length / PARTS);
  const first = Math.floor(start * rate);
  let before = momentOf(track, first);
  for (let index = first; index < last; index++) {
    const now = momentOf(track, index);
    const isSame = now.kind >= 0 && now.kind === before.kind;
    if (!isSame || length(minus(now.place, before.place)) > JUMP) return false;
    before = now;
  }
  return first < last;
}

/** Lists the bots that are there for a whole stretch. Those with the same name get a number. */
export function present(scene: Scene, stretch: Stretch): Choice[] {
  const first = Math.floor(stretch[0] * scene.rate);
  const bots = scene.tracks.flatMap((track, slot) =>
    isThere(track, scene.rate, stretch)
      ? [{ slot, name: scene.bots[momentOf(track, first).kind].name }]
      : [],
  );
  const isAlone = (name: string) => bots.filter((bot) => bot.name === name).length === 1;
  return bots.map(({ slot, name }) => ({
    slot,
    name: isAlone(name) ? name : `${name}, place ${slot + 1}`,
  }));
}
