// Lets somebody play a scenario. The server moves everything and decides what shots hit, and this file turns the view and counts.

import type { Begin, BlockState, Living, Moment, Scene, Shot, Sums } from './data';
import { JUMP, between, turning } from './tracks';
import {
  type Colour,
  type Eye,
  type Vec3,
  clamp,
  eyeAt,
  eyeOf,
  length,
  minus,
  plus,
} from './vectors';
import { type Ball, type Marks, type View, addLine } from './view';

const BEHIND = 1 / 60;
const STALL = 0.1;
const HIGHEST = 1.57;
const FLASH = 0.07;
const TICK = 0.05;
const DOT = 0.002;

/** The name of the left mouse button among the keys that are held. */
export const FIRE = 'Mouse0';

/** The name of the right mouse button among the keys that are held. */
export const SIGHTS = 'Mouse2';

const CROUCH = 'KeyC';
const WAYS = ['KeyW', 'KeyS', 'KeyA', 'KeyD'];
const SKILLS = ['ShiftLeft', 'KeyE', 'KeyQ', 'KeyV'];
const WEAPONS = ['Digit1', 'Digit2', 'Digit3', 'Digit4', 'Digit5', 'Digit6', 'Digit7', 'Digit8'];
const STROKES = new Map<string, [key: string, index: number]>([
  ['Space', ['jump', 0]],
  [CROUCH, ['crouch', 0]],
  [SIGHTS, ['sights', 0]],
  [FIRE, ['fire', 0]],
  ['KeyR', ['reload', 0]],
  ['KeyX', ['help', 0]],
  ...WEAPONS.map((code, index): [string, [string, number]] => [code, ['weapon', index]]),
  ...SKILLS.map((code, index): [string, [string, number]] => [code, ['skill', index]]),
  ...WAYS.map((code, index): [string, [string, number]] => [code, ['way', index]]),
]);
const BEAM: Colour = [1, 0.35, 0.3, 1];
const BULLET: Colour = [1, 0.9, 0.5, 1];
const CAMERA = 'KeyT';
const BODY: Colour = [0.3, 0.85, 0.5, 1];
const BODY_RADIUS = 26;
const BODY_DEPTH = 75;

/** The mouse and the view of the player. */
export interface Mouse {
  /** Steps of the mouse on an inch. */
  dpi: number;
  /** Centimetres of the mouse for a whole turn. */
  cm: number;
  /** The field of view in degrees. */
  field: number;
}

/** What a run has brought so far. */
export interface Count {
  /** Bots that died. */
  kills: number;
  /** Shots of the player that count for the accuracy. */
  shots: number;
  /** How many of them were hits. */
  hits: number;
  /** Health that they took. */
  damage: number;
  /** How often the player died. */
  deaths: number;
  /** The part of the player's health that is left. */
  health: number;
  /** Seconds since the start. */
  time: number;
  /** The score, if something counts it. */
  score: number | null;
  /** What the shots of all weapons have done, if the game shows that. */
  sums: Sums | null;
}

/** What the player held at the time of a picture. */
interface Held {
  /** How far the keys lead ahead and to the right, from -1 to 1. */
  keys: [number, number];
  /** Whether the keys are held that lead ahead, back, to the left and to the right. */
  held: boolean[];
  /** Whether the jump key is held. */
  jumps: boolean;
  /** Whether the crouch key is held. */
  crouches: boolean;
  /** Whether the key for a blink is held. */
  blinks: boolean;
  /** Whether the player aims down the sights. */
  aims: boolean;
  /** Whether the key for shooting is held. Like those after it, it does not count any more once the player has let go of it. */
  fires: boolean;
  /** Whether the key for reloading is held. */
  reloads: boolean;
  /** The place of the weapon whose key was pressed last, while it is held. */
  weapon: number | null;
  /** Whether the key that lets the weapon help to aim is held. */
  helps: boolean;
  /** The keys of the abilities, with a bit for each that is held. */
  skills: number;
}

/** What the player saw and where the mouse looked at the time of a picture. */
interface Look {
  /** When it was. */
  until: number;
  /** When what the picture showed was. */
  seen: number;
  /** How far the mouse has turned the view to the right. */
  yaw: number;
  /** How far the mouse has turned the view up. */
  pitch: number;
  /** The field of view without sights. */
  field: number;
  /** How many times as wide as high the picture is. */
  wide: number;
  /** How many steps the mouse has gone to the right since the start. */
  steps: number;
}

/** A key that the player pressed or let go of. */
interface Stroke {
  /** What the key is for. */
  key: string;
  /** Which weapon, ability or direction it is for. */
  index: number;
  /** Whether the player pressed it. */
  is_down: boolean;
  /** When that was, and where the mouse was then, by the same counts as in a picture. */
  at: { time: number; yaw: number; pitch: number; steps: number };
}

/** What the server should know about a picture. */
interface Wish {
  /** What the player held. */
  held: Held;
  /** What the player pressed or let go of since the last picture, in that order. */
  strokes: Stroke[];
  /** What the player saw. */
  look: Look;
}

/** A shot of a bot that the picture still shows. */
interface Beam extends Shot {
  /** Until when. */
  until: number;
}

/** The end of a shot of the player that the picture still shows. */
interface Dent {
  /** Where it is. */
  place: Vec3;
  /** Until when. */
  until: number;
}

/** A bot as the picture shows it. */
interface Now extends Living {
  /** Its place in the list. */
  slot: number;
  /** The share of its health that is left. */
  share: number;
}

/** What a run needs. */
export interface Setup {
  /** The picture. */
  view: View;
  /** Its scene. */
  scene: Scene;
  /** What the server said about the begin. */
  begin: Begin;
  /** Tells the server what the player does, and returns what happens then. */
  tell: (run: number, turn: object) => Promise<Moment[]>;
  /** The keys that are held. */
  keys: ReadonlySet<string>;
  /** The mouse and the view. */
  mouse: Mouse;
  /** Whether the button for shooting also jumps and leaps. */
  leaps: boolean;
  /** Whether automatic weapons that never have to be reloaded shoot all the time. */
  fires: boolean;
  /** What to do at the end, with what the run has brought if it had begun, and with what went wrong. */
  done: (count: Count | null, message?: string) => void;
}

/** Returns the name of a bot, which no other one of the run has. */
const nameOf = (slot: number, number: number): string => `${slot} ${number}`;

/** Returns where the picture of a moment is taken from, if the player is there. */
const eyesOf = ({ view, eyes }: Moment): Moment['eyes'] => view?.place ?? eyes;

/** Returns an angle in radians. */
const radians = (degrees: number): number => (degrees * Math.PI) / 180;

/** Short sounds for hits and kills. */
class Sounds {
  /** What plays them. */
  readonly context = new AudioContext();
  /** When the last one began. */
  private last = 0;

  /** Plays one, but not too many at once. */
  play(isKill: boolean): void {
    const now = this.context.currentTime;
    if (!isKill && now - this.last < TICK) return;
    this.last = now;
    const tone = this.context.createOscillator();
    const volume = this.context.createGain();
    tone.frequency.value = isKill ? 1250 : 820;
    volume.gain.setValueAtTime(0.07, now);
    volume.gain.exponentialRampToValueAtTime(0.0005, now + (isKill ? 0.12 : 0.05));
    tone.connect(volume).connect(this.context.destination);
    tone.start(now);
    tone.stop(now + 0.13);
  }
}

/** A run that somebody plays. */
export class Run {
  /** What it has brought so far. */
  readonly count: Count = {
    kills: 0,
    shots: 0,
    hits: 0,
    damage: 0,
    deaths: 0,
    health: 1,
    time: 0,
    score: null,
    sums: null,
  };
  /** Whether the time counts. */
  isOn = false;
  /** Seconds since the start. */
  clock = 0;
  /** When the last picture was drawn, by the clock of the page in milliseconds. */
  private drawn = 0;
  /** When what the picture shows was. */
  private shown = 0;
  /** How far the mouse has turned the view. */
  private readonly mouse: Eye;
  /** How far it had done so in what the last answer of the server is about. */
  private base: Eye;
  /** How many steps the mouse has gone to the right since the start. */
  private steps = 0;
  /** What the server has said, from what the picture shows on. */
  private readonly moments: Moment[];
  /** How the blocks are now that change during a run. */
  private readonly states: BlockState[];
  /** What the server has not heard yet, with a wish for each change of the keys. */
  private readonly wishes: Wish[] = [];
  /** What the player pressed or let go of since the last picture, in that order. */
  private strokes: Stroke[] = [];
  /** The place of the weapon whose key was pressed last, while it is held. */
  private weapon: number | null = null;
  /** Bots that are dead, though the picture may still show them. */
  private readonly dead = new Set<string>();
  /** Until when each bot glows. */
  private readonly flashes = new Map<string, number>();
  /** The shots of bots that the picture shows. */
  private beams: Beam[] = [];
  /** The ends of the shots of the player that it shows. */
  private dents: Dent[] = [];
  /** The sounds, from the first click on. */
  private sounds: Sounds | null = null;
  /** Whether the camera is behind the player. */
  private isBehind = false;
  /** Whether it has ended. */
  private isOver = false;
  /** The question that the server has to answer. */
  private asking: Promise<void> | null = null;
  /** Whether only the last question to the server is left. */
  private isClosing = false;

  /** Gets a run ready. */
  constructor(private readonly setup: Setup) {
    const { ahead, arms, camera } = setup.scene;
    this.mouse = eyeOf(ahead);
    if (camera && arms?.damage.every((damage) => damage === 0)) {
      this.isBehind = true;
      this.mouse.pitch = -HIGHEST;
    }
    this.base = { ...this.mouse };
    this.moments = [...setup.begin.moments];
    this.states = setup.scene.blocks.map(({ state }) => state);
    this.change(this.moments[0]);
  }

  /** The bullets that are left in the magazine and how many it holds, if it ever gets empty. */
  get ammo(): [number, number] | null {
    return this.newest.ammo;
  }

  /** The seconds that are left, if the game decides that while the run goes on. */
  get left(): number | null {
    const { ends } = this.newest;
    return typeof ends === 'number' ? Math.max(0, ends - this.clock) : null;
  }

  /** The last moment that the server has sent. */
  private get newest(): Moment {
    return this.moments[this.moments.length - 1];
  }

  /** The field of view without sights, as far as the scenario allows it. */
  private get field(): number {
    const [low, high] = this.setup.scene.fields ?? [0, 180];
    return clamp(this.setup.mouse.field, low, high);
  }

  /** Begins to count the time. */
  start(): void {
    this.sounds = new Sounds();
    this.isOn = true;
  }

  /** Turns the view by a movement of the mouse. Where the game decides the view, only the game limits it. */
  turn(x: number, y: number): void {
    if (!this.isOn) return;
    const { dpi, cm } = this.setup.mouse;
    const { view } = this.newest;
    const step = ((2 * Math.PI) / ((cm / 2.54) * dpi)) * (view?.pace ?? 1);
    this.steps += x;
    this.mouse.yaw += x * step;
    this.mouse.pitch -= y * step;
    if (!view) this.mouse.pitch = clamp(this.mouse.pitch, -HIGHEST, HIGHEST);
  }

  /** Hears that a key or a button of the mouse was pressed, and when, by the clock of the page. */
  press(key: string, when: number): void {
    if (this.isOn) this.note(key, true, when);
    if (key === CAMERA && this.setup.scene.camera) this.isBehind = !this.isBehind;
  }

  /** Hears that the player let go of a key or a button of the mouse, and when. */
  release(key: string, when: number): void {
    if (this.isOn) this.note(key, false, when);
  }

  /** Remembers what the player did with a key until the next picture, with the place of the mouse. The browser tells of all its moves before that first. */
  private note(code: string, is_down: boolean, when: number): void {
    const stroke = STROKES.get(code);
    if (!stroke) return;
    const [key, index] = stroke;
    if (key === 'fire' && this.firesAlone) return;
    const { yaw, pitch } = this.mouse;
    const time = this.clock + Math.max(0, when - this.drawn) / 1000;
    this.strokes.push({ key, index, is_down, at: { time, yaw, pitch, steps: this.steps } });
    if (key === 'weapon' && is_down) this.weapon = index;
    else if (key === 'weapon' && this.weapon === index) this.weapon = null;
  }

  /** Lets some time pass, and draws the picture of a time by the clock of the page. */
  frame(passed: number, when: number): void {
    if (this.isOver || this.isClosing) return;
    this.drawn = when;
    const { view, scene } = this.setup;
    const { newest } = this;
    if (this.isOn) this.clock = Math.min(this.clock + passed, newest.time + STALL);
    this.shown = scene.looks_back
      ? clamp(this.clock - BEHIND, this.shown, newest.time)
      : newest.time;
    while (this.moments.length > 1 && this.moments[1].time <= this.shown) this.pass();
    const { eyes, bots } = this.now();
    const alive = bots.filter(({ slot, number }) => !this.dead.has(nameOf(slot, number)));
    const shown = alive.map((bot) => ({
      ...bot,
      glow: (this.flashes.get(nameOf(bot.slot, bot.number)) ?? 0) > this.clock,
    }));
    const seat = this.isOn ? null : scene.seat;
    const eye = seat ? eyeAt(seat.turns) : this.eye();
    const place = seat ? plus(eyes, seat.place) : this.behind(eyes, eye);
    view.draw(place, eye, { bots: shown, field: this.zoomed(), marks: this.marks(place, eyes) });
    if (this.isOn) this.tell();
    this.count.time = this.clock;
    if (this.clock >= (newest.ends ?? (scene.time_limit || Infinity))) void this.close();
  }

  /** Shows the blocks as they are at a moment. */
  private change({ blocks }: Moment): void {
    for (const { number, state } of blocks) this.states[number] = state;
    this.setup.view.move(this.states);
  }

  /** Goes on to the next moment of the server, and shows the shots of the bots until then. */
  private pass(): void {
    this.moments.shift();
    if (this.moments[0].blocks.length) this.change(this.moments[0]);
    const until = this.clock + FLASH;
    this.beams.push(...this.moments[0].shots.map((shot) => ({ ...shot, until })));
  }

  /** Returns where the player looks: what the game says, and what the mouse has done since then. */
  private eye(): Eye {
    const { yaw, pitch } = this.mouse;
    const { view } = this.newest;
    if (!view) return { yaw, pitch };
    const [right, up, roll] = view.turns.map(radians);
    return {
      yaw: right + yaw - this.base.yaw,
      pitch: clamp(up + pitch - this.base.pitch, -HIGHEST, HIGHEST),
      roll,
    };
  }

  /** Returns where the camera is if the player has these eyes. */
  private behind(eyes: Vec3, { yaw, pitch }: Eye): Vec3 {
    const { camera } = this.setup.scene;
    if (!this.isBehind || !camera) return eyes;
    const [back, up] = camera;
    const level = Math.cos(pitch) * back;
    return plus(eyes, [
      -Math.cos(yaw) * level,
      -Math.sin(yaw) * level,
      up - Math.sin(pitch) * back,
    ]);
  }

  /** Returns the body of a player whose game has its camera somewhere else. */
  private seated(): Ball[] {
    const { seat } = this.setup.scene;
    const { eyes } = this.moments[0];
    if (!seat || !eyes || !length(seat.place)) return [];
    const place = plus(eyes, [0, 0, -seat.depth]);
    return [{ place, radius: seat.radius, paint: BODY }];
  }

  /** Whether the weapon shoots without a key, as with "Auto Fire" of Aimbeast (`Update Auto Firing` 79046). */
  private get firesAlone(): boolean {
    const { fires, scene } = this.setup;
    return fires && Boolean(scene.arms?.is_automatic) && !this.ammo;
  }

  /** Returns the field of view with the sights. */
  private zoomed(): number {
    const zoom = this.newest.view?.zoom ?? 1;
    if (zoom === 1) return this.field;
    return (Math.atan(Math.tan(radians(this.setup.mouse.field) / 2) * zoom) * 360) / Math.PI;
  }

  /** Returns what flies through the picture of a camera, where the shots of the player ended, and the player if the camera is not in the eyes. */
  private marks(camera: Vec3, eyes: Vec3): Marks {
    this.beams = this.beams.filter(({ until }) => until > this.clock);
    this.dents = this.dents.filter(({ until }) => until > this.clock);
    const lines: number[] = [];
    for (const { from, to } of this.beams) addLine(lines, from, to, BEAM);
    const balls = this.moments[0].balls.map(([x, y, z, radius]) => ({
      place: [x, y, z] as Vec3,
      radius: Math.max(radius, 2),
      paint: BULLET,
    }));
    const dents = this.dents.map(({ place }) => ({
      place,
      radius: DOT * length(minus(place, camera)),
      paint: BULLET,
    }));
    const [x, y, z] = eyes;
    const place: Vec3 = [x, y, z - BODY_DEPTH];
    const body = this.isBehind ? [{ place, radius: BODY_RADIUS, paint: BODY }] : this.seated();
    return { lines, balls: [...balls, ...dents, ...body], top: { lines: [], balls: [] } };
  }

  /** Returns what the picture shows, which may be between two moments of the server. */
  private now(): { eyes: Vec3; bots: Now[] } {
    const { scene } = this.setup;
    const from = this.moments[0];
    const to = this.moments[1] ?? from;
    const span = to.time - from.time;
    const part = span > 0 ? clamp((this.shown - from.time) / span, 0, 1) : 0;
    const mix = (a: Vec3, b: Vec3) => {
      const way = minus(b, a);
      return length(way) > JUMP ? a : plus(a, way, part);
    };
    const bots = from.bots.flatMap((bot, slot): Now[] => {
      if (!bot) return [];
      const next = to.bots[slot];
      const goal = next?.number === bot.number ? next : bot;
      const last = this.newest.bots[slot];
      const health = last?.number === bot.number ? last.health : bot.health;
      const place = mix(bot.place, goal.place);
      const size = between(bot.size, goal.size, part);
      const turn = turning(bot.turn, goal.turn, part);
      return [
        { ...bot, slot, place, size, turn, share: health / (scene.bots[bot.kind].health || 1) },
      ];
    });
    if (from.ahead && from.deaths > this.count.deaths) {
      Object.assign(this.mouse, eyeOf(from.ahead), this.isBehind ? { pitch: -HIGHEST } : {});
    }
    this.count.deaths = from.deaths;
    this.count.health = from.health;
    this.count.score = from.score;
    this.count.sums = from.sums ?? null;
    const eyes = eyesOf(from);
    return { eyes: eyes ? mix(eyes, eyesOf(to) ?? eyes) : scene.eyes, bots };
  }

  /** Tells the server what the player does, once it has answered all before. Of pictures with the same keys, it only hears of the last one. */
  private tell(): void {
    const wish = this.wish();
    const last = this.wishes.at(-1);
    const isSame = !wish.strokes.length && JSON.stringify(last?.held) === JSON.stringify(wish.held);
    if (last && isSame) wish.strokes = this.wishes.pop()?.strokes ?? [];
    this.wishes.push(wish);
    this.asking ??= this.ask().finally(() => {
      this.asking = null;
    });
  }

  /** Returns what the player does at the time of this picture. */
  private wish(): Wish {
    const { clock, shown, mouse, field, steps, strokes, weapon } = this;
    const { wide } = this.setup.view;
    const { keys, leaps } = this.setup;
    this.strokes = [];
    const held = WAYS.map((key) => keys.has(key));
    const [ahead, back, left, right] = held.map(Number);
    return {
      held: {
        keys: [ahead - back, right - left],
        held,
        jumps: keys.has('Space') || (leaps && keys.has(FIRE)),
        crouches: keys.has(CROUCH),
        blinks: keys.has(SKILLS[0]),
        aims: keys.has(SIGHTS),
        fires: keys.has(FIRE) || this.firesAlone,
        reloads: keys.has('KeyR'),
        weapon,
        helps: keys.has('KeyX'),
        skills: SKILLS.reduce((all, key, bit) => all + Number(keys.has(key)) * 2 ** bit, 0),
      },
      strokes,
      look: { until: clock, seen: shown, yaw: mouse.yaw, pitch: mouse.pitch, field, wide, steps },
    };
  }

  /** Asks the server what happens next, one wish after the other until it knows all. */
  private async ask(): Promise<void> {
    const wish = this.wishes.shift();
    if (!wish) return;
    const { tell, begin } = this.setup;
    try {
      const turn = { ...wish.held, ...wish.look, strokes: wish.strokes, glides: true };
      this.learn(wish, await tell(begin.number, turn));
    } catch (error) {
      this.end(error instanceof Error ? error.message : String(error));
      return;
    }
    await this.ask();
  }

  /** Takes what the server has answered to a wish. */
  private learn({ look }: Wish, moments: Moment[]): void {
    if (!moments.length) return;
    for (const moment of moments) {
      this.strike(this.newest, moment);
      this.moments.push(moment);
    }
    this.base = { yaw: look.yaw, pitch: look.pitch };
  }

  /** Counts and shows what the shots of the player did until a moment, from the one before it. */
  private strike(last: Moment, { strikes, counted, volleys }: Moment): void {
    const until = this.clock + FLASH;
    this.dents.push(...volleys.map(({ to }) => ({ place: to, until })));
    [this.count.shots, this.count.hits] = counted;
    const left = new Map(last.bots.map((bot, slot) => [slot, bot?.health ?? 0]));
    for (const { slot, number, damage, is_kill } of strikes) {
      const kind = last.bots[slot]?.kind;
      const isHurt = kind === undefined || !this.setup.scene.bots[kind].is_invincible;
      const health = left.get(slot) ?? 0;
      if (isHurt) this.count.damage += is_kill ? Math.min(damage, health) : damage;
      left.set(slot, health - damage);
      this.flashes.set(nameOf(slot, number), until);
      if (!is_kill) continue;
      this.dead.add(nameOf(slot, number));
      this.count.kills++;
    }
    if (strikes.length) this.sounds?.play(strikes.some(({ is_kill }) => is_kill));
  }

  /** Ends the run once the server has answered everything, and has said what the score is. */
  private async close(): Promise<void> {
    this.isClosing = true;
    await this.asking;
    this.count.score = this.newest.score;
    this.count.sums = this.newest.sums ?? null;
    this.end();
  }

  /** Ends the run. */
  end(message?: string): void {
    if (this.isOver) return;
    this.isOver = true;
    void this.sounds?.context.close();
    this.setup.done(this.isOn ? this.count : null, message);
  }
}
