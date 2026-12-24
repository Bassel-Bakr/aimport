// Lets somebody play a scenario. The server moves everything, and this file turns the view, shoots and counts.

import { type Target, aimedAt } from './aim';
import type { Arms, Begin, Living, Moment, Scene, Shot } from './data';
import { type Flying, fly, launch } from './flight';
import { between } from './tracks';
import {
  type Colour,
  type Eye,
  type Vec3,
  axes,
  clamp,
  eyeOf,
  length,
  minus,
  plus,
  scale,
} from './vectors';
import { type Marks, type View, addLine } from './view';

const LEAD = 0.035;
const FLASH = 0.07;
const TICK = 0.05;
const QUICKEST = 0.005;
const HANDS: Arms = {
  name: '',
  damage: [1, 1],
  bullets: 1,
  interval: 0.1,
  is_automatic: false,
  spread: 0,
  reach: null,
  projectile: null,
};
const BEAM: Colour = [1, 0.35, 0.3, 1];
const BULLET: Colour = [1, 0.9, 0.5, 1];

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
  /** Shots of the player. */
  shots: number;
  /** Shots that met something. */
  hits: number;
  /** Health that they took. */
  damage: number;
  /** How often the player died. */
  deaths: number;
  /** The part of the player's health that is left. */
  health: number;
  /** Seconds since the start. */
  time: number;
}

/** A shot of a bot that the picture still shows. */
interface Beam extends Shot {
  /** Until when. */
  until: number;
}

/** A hit that the server should know. */
interface Hit {
  /** The place of the bot in the list. */
  slot: number;
  /** The number of the bot. */
  number: number;
  /** The damage. */
  damage: number;
  /** When it was. */
  time: number;
}

/** A bot between two moments of the server. */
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
  /** What to do at the end, with what the run has brought if it had begun, and with what went wrong. */
  done: (count: Count | null, message?: string) => void;
}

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
  readonly count: Count = { kills: 0, shots: 0, hits: 0, damage: 0, deaths: 0, health: 1, time: 0 };
  /** Whether the time counts. */
  isOn = false;
  /** Seconds since the start. */
  clock = 0;
  /** Where the player looks. */
  private readonly camera: Eye;
  /** What the server has said, from now on. */
  private readonly moments: Moment[];
  /** Bots that are dead, though the server may not know it yet. */
  private readonly dead = new Set<number>();
  /** Until when each bot glows. */
  private readonly flashes = new Map<number, number>();
  /** The projectiles in the air. */
  private flying: Flying[] = [];
  /** The shots of bots that the picture shows. */
  private beams: Beam[] = [];
  /** Hits that the server does not know. */
  private fresh: Hit[] = [];
  /** Hits that are on their way to it. */
  private sent: Hit[] = [];
  /** The sounds, from the first click on. */
  private sounds: Sounds | null = null;
  /** When the next shot is possible. */
  private nextShot = 0;
  /** Whether it has ended. */
  private isOver = false;
  /** Whether the button is held. */
  private isHeld = false;
  /** Whether the button was pressed and nothing came of it yet. */
  private isPressed = false;
  /** Whether the server has a question to answer. */
  private isAsking = false;

  /** Gets a run ready. */
  constructor(private readonly setup: Setup) {
    this.camera = eyeOf(setup.scene.ahead);
    this.moments = [...setup.begin.moments];
  }

  /** The last moment that the server has sent. */
  private get newest(): Moment {
    return this.moments[this.moments.length - 1];
  }

  /** Begins to count the time. */
  start(): void {
    this.sounds = new Sounds();
    this.isOn = true;
  }

  /** Turns the view by a movement of the mouse. */
  turn(x: number, y: number): void {
    if (!this.isOn) return;
    const { dpi, cm } = this.setup.mouse;
    const step = (2 * Math.PI) / ((cm / 2.54) * dpi);
    this.camera.yaw += x * step;
    this.camera.pitch = clamp(this.camera.pitch - y * step, -1.55, 1.55);
  }

  /** Holds the button or lets it go. */
  hold(isHeld: boolean): void {
    this.isHeld = isHeld;
    this.isPressed ||= isHeld;
  }

  /** Lets some time pass, and draws the picture. */
  frame(passed: number): void {
    if (this.isOver) return;
    const { view, scene, mouse } = this.setup;
    if (this.isOn) this.clock = Math.min(this.clock + passed, this.newest.time);
    while (this.moments.length > 2 && this.moments[1].time <= this.clock) this.pass();
    const { eyes, bots } = this.now();
    if (this.isOn) {
      this.shoot(eyes, bots);
      this.fly(passed, bots);
      void this.tell();
    }
    const alive = bots.filter((bot) => !this.dead.has(bot.number));
    const shown = alive.map((bot) => ({
      ...bot,
      glow: (this.flashes.get(bot.number) ?? 0) > this.clock,
    }));
    view.draw(eyes, this.camera, { bots: shown, field: mouse.field, marks: this.marks() });
    this.count.time = this.clock;
    const isLate = scene.time_limit && this.clock >= scene.time_limit;
    if (isLate || (scene.kill_limit && this.count.kills >= scene.kill_limit)) this.end();
  }

  /** Goes on to the next moment of the server, and shows the shots of the bots until then. */
  private pass(): void {
    this.moments.shift();
    const until = this.clock + FLASH;
    this.beams.push(...this.moments[0].shots.map((shot) => ({ ...shot, until })));
  }

  /** Returns what flies through the picture. */
  private marks(): Marks {
    this.beams = this.beams.filter(({ until }) => until > this.clock);
    const lines: number[] = [];
    for (const { from, to } of this.beams) addLine(lines, from, to, BEAM);
    const radius = Math.max(this.setup.scene.arms?.projectile?.radius ?? 0, 2);
    const balls = this.flying.map(({ place }) => ({ place, radius, paint: BULLET }));
    return { lines, balls, top: { lines: [], balls: [] } };
  }

  /** Returns where everything is now, between two moments of the server. */
  private now(): { eyes: Vec3; bots: Now[] } {
    const { scene } = this.setup;
    const from = this.moments[0];
    const to = this.moments[1] ?? from;
    const span = to.time - from.time;
    const part = span > 0 ? clamp((this.clock - from.time) / span, 0, 1) : 0;
    const mix = (a: Vec3, b: Vec3) => {
      const way = minus(b, a);
      return length(way) > 300 ? a : plus(a, way, part);
    };
    const bots = from.bots.flatMap((bot, slot): Now[] => {
      if (!bot) return [];
      const next = to.bots[slot];
      const goal = next?.number === bot.number ? next : bot;
      const place = mix(bot.place, goal.place);
      const size = between(bot.size, goal.size, part);
      const share = this.health(bot, slot) / (scene.bots[bot.kind].health || 1);
      return [{ ...bot, slot, place, size, share }];
    });
    this.count.deaths = from.deaths;
    this.count.health = from.health;
    return { eyes: from.eyes ? mix(from.eyes, to.eyes ?? from.eyes) : scene.eyes, bots };
  }

  /** Returns the health of a bot after all hits, also those that the server does not know yet. */
  private health(bot: Living, slot: number): number {
    const last = this.newest.bots[slot];
    const known = last?.number === bot.number ? last.health : bot.health;
    const open = [...this.sent, ...this.fresh].filter((hit) => hit.number === bot.number);
    return open.reduce((left, hit) => left - hit.damage, known);
  }

  /** Shoots as often as the weapon does. */
  private shoot(eyes: Vec3, bots: Now[]): void {
    const arms = this.setup.scene.arms ?? HANDS;
    const goesOn = arms.is_automatic && this.isHeld;
    if ((this.isPressed || goesOn) && this.nextShot <= this.clock) {
      this.nextShot = Math.max(this.nextShot, this.clock - 0.05);
      const last = goesOn ? this.clock : this.nextShot;
      while (this.nextShot <= last) {
        this.fire(arms, eyes, bots);
        this.nextShot += Math.max(arms.interval, QUICKEST);
      }
      this.isPressed = false;
    }
    if (!this.isHeld && !arms.is_automatic) this.isPressed = false;
  }

  /** Fires one shot. */
  private fire(arms: Arms, eyes: Vec3, bots: Now[]): void {
    const { projectile, reach, spread } = arms;
    const ways = Array.from({ length: Math.max(1, Math.round(arms.bullets)) }, () =>
      this.way(spread),
    );
    this.count.shots++;
    if (projectile) {
      this.flying.push(...ways.map((way) => launch(projectile, eyes, way)));
      return;
    }
    const met = ways.map((way) => this.meet(bots, eyes, way, reach ?? Infinity));
    this.land(
      arms,
      met.filter((target) => target !== null && target !== 'wall'),
    );
  }

  /** Lets the projectiles in the air fly on, and what they meet takes the damage. */
  private fly(passed: number, bots: Now[]): void {
    const { arms } = this.setup.scene;
    const kind = arms?.projectile;
    if (!arms || !kind || !this.flying.length) return;
    const { left, ended } = fly(kind, this.flying, passed, (from, way, far) =>
      this.meet(bots, from, way, far, kind.radius),
    );
    this.flying = left;
    for (const { place, target } of ended) {
      if (target) this.land(arms, [target, ...this.shaken(kind.blast, place, target.bot, bots)]);
    }
  }

  /** Returns all bots that an explosion hits besides the one that was met. */
  private shaken(blast: number, place: Vec3, first: Now, bots: Now[]): Target<Now>[] {
    if (!blast) return [];
    const { scene } = this.setup;
    const others = bots.filter((bot) => bot !== first && !scene.bots[bot.kind].is_helper);
    const all = others.map((bot) => ({ bot, isHead: false, far: length(minus(bot.place, place)) }));
    return all.filter(({ bot, far }) => far - scene.bots[bot.kind].radius * bot.size[0] <= blast);
  }

  /** Lets one shot hit some bots. */
  private land(arms: Arms, targets: Target<Now>[]): void {
    const { scene } = this.setup;
    const counts = ({ bot, isHead }: Target<Now>) => isHead || !scene.bots[bot.kind].only_headshots;
    const hits = targets
      .filter((target) => counts(target) && !this.dead.has(target.bot.number))
      .map((target) => this.hit(arms, target));
    if (!hits.length) return;
    this.count.hits++;
    this.sounds?.play(hits.includes(true));
  }

  /** Returns what a bullet with a radius meets on a way: a bot, a wall or nothing. */
  private meet(
    bots: Now[],
    from: Vec3,
    way: Vec3,
    far: number,
    ball = 0,
  ): Target<Now> | 'wall' | null {
    const { scene, view } = this.setup;
    const alive = bots.filter((bot) => !this.dead.has(bot.number));
    const target = aimedAt(from, way, alive, scene.bots, ball);
    const isNear = target !== null && target.far <= far;
    if (view.blocks(from, way, isNear ? target.far : far)) return 'wall';
    return isNear ? target : null;
  }

  /** Takes the health of a bot. Returns whether that kills it. */
  private hit(arms: Arms, { bot, isHead }: Target<Now>): boolean {
    const damage = arms.damage[isHead ? 1 : 0];
    const left = this.health(bot, bot.slot);
    this.fresh.push({ slot: bot.slot, number: bot.number, damage, time: this.clock });
    this.flashes.set(bot.number, this.clock + FLASH);
    if (this.setup.scene.bots[bot.kind].is_invincible) return false;
    this.count.damage += Math.min(damage, Math.max(left, 0));
    if (left - damage > 0) return false;
    this.dead.add(bot.number);
    this.count.kills++;
    return true;
  }

  /** Returns where a bullet flies, at most so many degrees beside the crosshair. */
  private way(spread: number): Vec3 {
    const [ahead, right, up] = axes(this.camera);
    if (!spread) return ahead;
    const far = Math.tan(((spread * Math.PI) / 180) * Math.sqrt(Math.random()));
    const angle = 2 * Math.PI * Math.random();
    const way = plus(plus(ahead, right, far * Math.cos(angle)), up, far * Math.sin(angle));
    return scale(way, 1 / length(way));
  }

  /** Tells the server what the player does, and takes what happens then. */
  private async tell(): Promise<void> {
    if (this.isAsking || this.newest.time > this.clock + LEAD) return;
    this.isAsking = true;
    this.sent = this.fresh;
    this.fresh = [];
    const { keys, tell, begin } = this.setup;
    const way = (ahead: string, back: string) => Number(keys.has(ahead)) - Number(keys.has(back));
    const turn = {
      until: this.clock + 1.5 * LEAD,
      yaw: this.camera.yaw,
      keys: [way('KeyW', 'KeyS'), way('KeyD', 'KeyA')],
      jumps: keys.has('Space'),
      hits: this.sent,
    };
    try {
      this.moments.push(...(await tell(begin.number, turn)));
      this.sent = [];
    } catch (error) {
      this.end(error instanceof Error ? error.message : String(error));
    }
    this.isAsking = false;
  }

  /** Ends the run. */
  end(message?: string): void {
    if (this.isOver) return;
    this.isOver = true;
    void this.sounds?.context.close();
    this.setup.done(this.isOn ? this.count : null, message);
  }
}
