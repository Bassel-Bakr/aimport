// Tests for a run that somebody plays.

import { beforeAll, expect, test } from 'bun:test';

import type { Moment, Scene, Seat } from './data';
import { type Setup, FIRE, Run } from './run';
import type { Eye, Vec3 } from './vectors';
import type { Picture } from './view';

/** What the picture was told to draw. */
interface Drawn {
  /** Where the camera was. */
  place: Vec3;
  /** Where it looked. */
  eye: Eye;
  /** The bots and the rest. */
  picture: Picture;
}

beforeAll(() => {
  Object.assign(globalThis, { AudioContext: Object });
});

/** Gets a run ready, and returns it with what it draws and what it tells the server. */
function ready(more: Partial<Scene>, moment: Partial<Moment>, fires = false) {
  const scene = {
    ahead: [1, 0, 0],
    eyes: [0, 0, 0],
    bots: [],
    blocks: [],
    looks_back: false,
    camera: null,
    seat: null,
    arms: { is_automatic: true, damage: [1, 1] },
    ...more,
  };
  const lists = { blocks: [], bots: [], balls: [], shots: [] };
  const begun = { time: 0, eyes: [0, 0, 100], deaths: 0, ammo: null, ...lists, ...moment };
  const drawn: Drawn[] = [];
  const told: Record<string, unknown>[] = [];
  const keys = new Set<string>();
  const setup = {
    view: {
      move: () => undefined,
      draw: (place: Vec3, eye: Eye, picture: Picture) => drawn.push({ place, eye, picture }),
    },
    scene,
    begin: { number: 1, moments: [begun] },
    tell: (_: number, turn: object) => {
      told.push({ ...turn });
      return Promise.resolve([]);
    },
    keys,
    mouse: { dpi: 800, cm: 40, field: 103 },
    leaps: false,
    fires,
    done: () => undefined,
  };
  return { run: new Run(setup as unknown as Setup), drawn, told, keys };
}

test('a run waits for its begin at the camera of the game, which sees the player', () => {
  const seat: Seat = { place: [-10, 0, 8000], turns: [0, -90, 0], radius: 150, depth: 60 };
  const { run, drawn } = ready({ seat }, {});
  run.frame(0, 0);
  expect(drawn[0].place).toEqual([-10, 0, 8100]);
  expect(drawn[0].eye.pitch).toBeCloseTo(-Math.PI / 2);
  expect(drawn[0].picture.marks?.balls).toMatchObject([{ place: [0, 0, 40], radius: 150 }]);
  run.start();
  run.frame(0, 0);
  expect(drawn[1].place).toEqual([0, 0, 100]);
});

/** Tells the server's view of a run in which the button was pressed and let go before the first picture: whether the weapon shoots, and how many strokes there were. */
function shots(fires: boolean, ammo: [number, number] | null): unknown[] {
  const { run, told, keys } = ready({}, { ammo }, fires);
  run.start();
  keys.add(FIRE);
  run.press(FIRE, 0);
  keys.delete(FIRE);
  run.release(FIRE, 0);
  run.frame(0.01, 10);
  const { fires: isHeld, strokes } = told[0] as { fires: boolean; strokes: unknown[] };
  return [isHeld, strokes.length];
}

test('auto fire holds the button of weapons that never have to be reloaded', () => {
  expect(shots(true, null)).toEqual([true, 0]);
  expect(shots(true, [5, 5])).toEqual([false, 2]);
  expect(shots(false, null)).toEqual([false, 2]);
});
