// Lets somebody play a scenario. The server moves everything, and this file turns the view, shoots and counts.

import { axes } from './view.js';

const LEAD = 0.035;
const FLASH = 0.07;
const TICK = 0.05;
const QUICKEST = 0.005;

const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];

/** Returns how far a ray reaches until it meets a ball around a point, or infinity. */
function meetsBall(from, way, middle, radius) {
  const to = sub(middle, from), along = dot(to, way);
  const left = radius * radius - dot(to, to) + along * along;
  const far = along - Math.sqrt(Math.max(left, 0));
  return left < 0 || far < 0 ? Infinity : far;
}

/** Returns how far a ray reaches until it is within all pairs of limits, each with its start, speed and half width. */
function meetsSlabs(slabs, [start, end] = [0, Infinity]) {
  for (const [place, speed, half] of slabs) {
    if (Math.abs(speed) < 1e-9) {
      if (Math.abs(place) > half) return Infinity;
      continue;
    }
    const ends = [(-half - place) / speed, (half - place) / speed].sort((a, b) => a - b);
    start = Math.max(start, ends[0]);
    end = Math.min(end, ends[1]);
  }
  return start <= end ? start : Infinity;
}

/** Returns how far a ray reaches until it meets the body of a bot, or infinity. */
function meetsBody(from, way, middle, { shape, radius, height }) {
  if (shape === 'sphere') return meetsBall(from, way, middle, radius);
  const place = sub(from, middle);
  const upright = [place[2], way[2], height / 2];
  if (shape === 'box') return meetsSlabs([[place[0], way[0], radius], [place[1], way[1], radius], upright]);
  const a = way[0] ** 2 + way[1] ** 2, b = place[0] * way[0] + place[1] * way[1];
  const c = place[0] ** 2 + place[1] ** 2 - radius * radius;
  if (a < 1e-12) return c > 0 ? Infinity : meetsSlabs([upright]);
  const root = b * b - a * c;
  if (root < 0) return Infinity;
  const ends = [(-b - Math.sqrt(root)) / a, (-b + Math.sqrt(root)) / a];
  return ends[1] < 0 ? Infinity : meetsSlabs([upright], [Math.max(0, ends[0]), ends[1]]);
}

/** Returns what a ray meets first: a bot and whether it is its head, or nothing. */
export function aimedAt(from, way, bots, kinds) {
  let best = { far: Infinity };
  for (const bot of bots) {
    const kind = kinds[bot.kind];
    if (kind.is_helper) continue;
    const body = meetsBody(from, way, bot.place, kind);
    const [x, y, z] = bot.place;
    const head = kind.head ? meetsBall(from, way, [x, y, z + kind.head[1]], kind.head[0]) : Infinity;
    const far = Math.min(body, head);
    if (far < best.far) best = { far, bot, isHead: head <= body };
  }
  return best.bot ? best : null;
}

/** Short sounds for hits and kills. */
class Sounds {
  constructor() {
    this.context = new AudioContext();
    this.last = 0;
  }

  /** Plays one, but not too many at once. */
  play(isKill) {
    const now = this.context.currentTime;
    if (!isKill && now - this.last < TICK) return;
    this.last = now;
    const tone = this.context.createOscillator(), volume = this.context.createGain();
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
  /** Takes the picture, its scene, the begin of the run from the server, a way to ask the server, and what to do at the end. */
  constructor({ view, scene, begin, ask, keys, settings, done }) {
    Object.assign(this, { view, scene, ask, keys, settings, done });
    this.number = begin.number;
    this.moments = begin.moments;
    this.camera = { yaw: Math.atan2(scene.ahead[1], scene.ahead[0]), pitch: Math.asin(Math.max(-1, Math.min(1, scene.ahead[2]))) };
    this.clock = 0;
    this.isOn = false;
    this.isOver = false;
    this.isHeld = false;
    this.isAsking = false;
    this.nextShot = 0;
    this.fresh = [];
    this.sent = [];
    this.dead = new Set();
    this.flashes = new Map();
    this.count = { kills: 0, shots: 0, hits: 0, damage: 0, deaths: 0, time: 0 };
  }

  /** Begins to count the time. */
  start() {
    this.sounds = new Sounds();
    this.isOn = true;
  }

  /** Turns the view by a movement of the mouse. */
  turn(x, y) {
    if (!this.isOn) return;
    const { dpi, cm } = this.settings;
    const step = 2 * Math.PI / (cm / 2.54 * dpi);
    this.camera.yaw += x * step;
    this.camera.pitch = Math.max(-1.55, Math.min(1.55, this.camera.pitch - y * step));
  }

  /** Holds the button or lets it go. */
  hold(isHeld) {
    this.isHeld = isHeld;
    this.isPressed ||= isHeld;
  }

  /** Lets some time pass, and draws the picture. */
  frame(passed) {
    if (this.isOver) return;
    if (this.isOn) this.clock = Math.min(this.clock + passed, this.moments.at(-1).time);
    while (this.moments.length > 2 && this.moments[1].time <= this.clock) this.moments.shift();
    const { eyes, bots } = this.now();
    if (this.isOn) {
      this.shoot(eyes, bots);
      this.tell();
    }
    const alive = bots.filter(bot => !this.dead.has(bot.number));
    alive.forEach(bot => { bot.glow = this.flashes.get(bot.number) > this.clock; });
    this.view.draw(eyes, this.camera, { bots: alive, field: this.settings.field });
    const { time_limit, kill_limit } = this.scene;
    this.count.time = this.clock;
    if ((time_limit && this.clock >= time_limit) || (kill_limit && this.count.kills >= kill_limit)) this.end();
  }

  /** Returns where everything is now, between two moments of the server. */
  now() {
    const [from, to = from] = this.moments;
    const span = to.time - from.time;
    const part = span > 0 ? Math.max(0, Math.min(1, (this.clock - from.time) / span)) : 0;
    const mix = (a, b) => Math.hypot(...sub(b, a)) > 300 ? a : a.map((v, i) => v + (b[i] - v) * part);
    const eyes = from.eyes ? mix(from.eyes, to.eyes) : this.scene.eyes;
    const bots = from.bots.flatMap((bot, slot) => {
      if (!bot) return [];
      const next = to.bots[slot];
      const place = next?.number === bot.number ? mix(bot.place, next.place) : bot.place;
      return [{ ...bot, slot, place, share: this.health(bot, slot) / (this.scene.bots[bot.kind].health || 1) }];
    });
    this.count.deaths = from.deaths;
    return { eyes, bots };
  }

  /** Returns the health of a bot after all hits, also those that the server does not know yet. */
  health(bot, slot) {
    const last = this.moments.at(-1).bots[slot];
    const known = last?.number === bot.number ? last.health : bot.health;
    const open = [...this.sent, ...this.fresh].filter(hit => hit.number === bot.number);
    return open.reduce((left, hit) => left - hit.damage, known);
  }

  /** Shoots as often as the weapon does. */
  shoot(eyes, bots) {
    const { arms } = this.scene;
    const isWanted = this.isPressed || (this.isHeld && (arms?.is_automatic ?? false));
    if (isWanted && this.nextShot <= this.clock) {
      this.nextShot = Math.max(this.nextShot, this.clock - 0.05);
      do {
        this.fire(eyes, bots);
        this.nextShot += Math.max(arms?.interval ?? 0.1, QUICKEST);
      } while (arms?.is_automatic && this.isHeld && this.nextShot <= this.clock);
      this.isPressed = false;
    }
    if (!this.isHeld && !arms?.is_automatic) this.isPressed = false;
  }

  /** Fires one shot. */
  fire(eyes, bots) {
    const arms = this.scene.arms ?? { damage: [1, 1], bullets: 1, spread: 0, reach: null };
    let isHit = false, isKill = false;
    for (let bullet = 0; bullet < Math.max(1, Math.round(arms.bullets)); bullet++) {
      const alive = bots.filter(bot => !this.dead.has(bot.number));
      const way = this.way(arms.spread);
      const target = aimedAt(eyes, way, alive, this.scene.bots);
      if (!target || target.far > (arms.reach ?? Infinity) || this.view.blocks(eyes, way, target.far)) continue;
      const { bot, isHead } = target, kind = this.scene.bots[bot.kind];
      if (kind.only_headshots && !isHead) continue;
      const damage = arms.damage[isHead ? 1 : 0];
      const left = this.health(bot, bot.slot);
      this.fresh.push({ slot: bot.slot, number: bot.number, damage, time: this.clock });
      this.flashes.set(bot.number, this.clock + FLASH);
      isHit = true;
      if (kind.is_invincible) continue;
      this.count.damage += Math.min(damage, Math.max(left, 0));
      if (left - damage <= 0) {
        this.dead.add(bot.number);
        this.count.kills++;
        isKill = true;
      }
    }
    this.count.shots++;
    this.count.hits += isHit;
    if (isHit) this.sounds.play(isKill);
  }

  /** Returns where a bullet flies, at most so many degrees beside the crosshair. */
  way(spread) {
    const [ahead, right, up] = axes(this.camera);
    if (!spread) return ahead;
    const far = Math.tan(spread * Math.PI / 180 * Math.sqrt(Math.random())), angle = 2 * Math.PI * Math.random();
    const way = ahead.map((v, i) => v + far * (Math.cos(angle) * right[i] + Math.sin(angle) * up[i]));
    const length = Math.hypot(...way);
    return way.map(v => v / length);
  }

  /** Tells the server what the player does, and takes what happens then. */
  async tell() {
    if (this.isAsking || this.moments.at(-1).time > this.clock + LEAD) return;
    this.isAsking = true;
    this.sent = this.fresh;
    this.fresh = [];
    const way = (plus, minus) => this.keys.has(plus) - this.keys.has(minus);
    const turn = { until: this.clock + 1.5 * LEAD, yaw: this.camera.yaw, keys: [way('KeyW', 'KeyS'), way('KeyD', 'KeyA')], jumps: this.keys.has('Space'), hits: this.sent };
    try {
      const moments = await this.ask(`/api/turn?run=${this.number}`, turn);
      this.moments.push(...moments);
      this.sent = [];
    } catch (error) {
      this.end(error.message);
    }
    this.isAsking = false;
  }

  /** Ends the run. */
  end(message) {
    if (this.isOver) return;
    this.isOver = true;
    this.sounds?.context.close();
    this.done(this.isOn ? this.count : null, message);
  }
}
