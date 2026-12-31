// Both pictures, and everything that the mouse and the keyboard do in them.

import {
  Component,
  DestroyRef,
  type ElementRef,
  afterNextRender,
  afterRenderEffect,
  inject,
  signal,
  viewChildren,
} from '@angular/core';

import type { Scene } from '../core/data';
import { FIRE, type Run, SIGHTS } from '../core/run';
import { looped } from '../core/stretch';
import { SAMPLE, clockOf, panelOf } from '../core/tally';
import { blocksAt, eyesAt } from '../core/tracks';
import { above } from '../core/measure';
import { type Colour, type Vec3, axes, clamp, length, minus, plus } from '../core/vectors';
import { type Marks, type Shown, View, placeAt } from '../core/view';
import { Builder } from '../state/builder';
import { Grip } from '../state/grip';
import { Notice } from '../state/notice';
import { Panes } from '../state/panes';
import { Pictures } from '../state/pictures';
import { Session } from '../state/session';

const PATIENCE = 700;
const WALK = 900;
const TURN = 0.0035;
const BEHIND = 450;
const APART = 60;
const PLAYER: Colour = [0.21, 0.95, 0.78, 1];

/** Tells whether somebody types into something. */
const isTyping = ({ target }: Event): boolean =>
  target instanceof Element &&
  target.matches('input:not([type="range"], [type="checkbox"]), select, textarea');

/** Tells whether something worked soon. Some browsers never answer. */
function works(promise: Promise<unknown>): Promise<boolean> {
  const late = new Promise<boolean>((done) => setTimeout(done, PATIENCE, false));
  const worked = promise.then(
    () => true,
    () => false,
  );
  return Promise.race([worked, late]);
}

/** Shows the scenario and its conversion with the same camera. */
@Component({
  selector: 'app-stage',
  templateUrl: './stage.html',
  host: {
    '(window:keydown)': 'press($event)',
    '(window:keyup)': 'free($event.code, $event.timeStamp)',
    '(window:blur)': 'freeAll($event.timeStamp)',
    '(window:contextmenu)': 'session.run() || pictures.keys.clear()',
    '(window:mouseup)': 'lift($event)',
    '(window:mousemove)': 'session.run()?.run?.turn($event.movementX, $event.movementY)',
    '(document:pointerlockchange)': 'release()',
  },
})
export class Stage {
  /** The scenario that is shown. */
  protected readonly session = inject(Session);
  /** The camera and the keys. */
  protected readonly pictures = inject(Pictures);
  /** The copy that somebody edits. */
  protected readonly builder = inject(Builder);
  /** What the mouse does with it. */
  private readonly grip = inject(Grip);
  /** What is open on the page. */
  private readonly panes = inject(Panes);
  /** What says that something does not work. */
  protected readonly notice = inject(Notice);
  /** The boxes of both pictures. */
  private readonly figures = viewChildren<ElementRef<HTMLElement>>('figure');
  /** The canvas of each picture. */
  private readonly canvases = viewChildren<ElementRef<HTMLCanvasElement>>('canvas');
  /** How the run goes. */
  protected readonly score = signal('');
  /** Whether the run waits for the first click. */
  protected readonly waits = signal(false);
  /** Where the bot was that the camera follows. */
  private followed: Vec3 | null = null;
  /** When the last picture was drawn. */
  private before = 0;
  /** What the screen of KovaaKs last showed about a run, and until when it stays like that. */
  private panel: { run: Run; until: number; text: string } | null = null;

  /** Begins to draw as soon as the pictures are there. */
  constructor() {
    this.session.begin = (side) => void this.take(side);
    afterRenderEffect(() => {
      const lower = this.session.other() && this.figures()[1];
      lower?.nativeElement.scrollIntoView({ block: 'nearest' });
    });
    let next = 0;
    const frame = (now: number) => {
      this.frame(now);
      next = requestAnimationFrame(frame);
    };
    afterNextRender(() => {
      try {
        this.pictures.views = this.canvases().map(({ nativeElement }) => new View(nativeElement));
        next = requestAnimationFrame(frame);
      } catch (error) {
        this.notice.complain(error);
      }
    });
    inject(DestroyRef).onDestroy(() => cancelAnimationFrame(next));
  }

  /** Returns what a picture shows, before the name of its game. */
  protected caption(side: number): string {
    const other = this.session.other();
    if (side) return other ? `${other.name}, ` : 'Conversion, ';
    if (this.builder.isOn()) return 'Your copy, ';
    if (other) return `${this.session.title()}, `;
    return this.session.converts() ? 'Original, ' : '';
  }

  /** Draws the next picture. */
  private frame(now: number): void {
    const { session } = this;
    const passed = Math.min(0.1, (now - this.before) / 1000);
    this.before = now;
    const played = session.run();
    const pair = session.pair();
    if (played) {
      const { run, side } = played;
      run.frame(passed, now);
      const { health, score } = run.count;
      const { ammo } = run;
      const isKovaaks = session.games()[side] === 'KovaaKs';
      this.score.set(
        `${isKovaaks ? this.kovaaks(run, now) : this.aimbeast(run)}${
          ammo ? `   ${ammo[0]} of ${ammo[1]} bullets` : ''
        }${health < 1 ? `   ${Math.ceil(100 * health)} health` : ''}${
          score === null || isKovaaks ? '' : `   ${Math.round(score)} points`
        }`,
      );
      return;
    }
    if (!pair) return;
    this.walk(passed);
    const next = (time: number) => looped(time + passed * session.speed(), session.stretch());
    if (session.plays()) session.time.update(next);
    pair.scenes.forEach((scene, side) => this.draw(scene, side));
  }

  /** Writes the time that is left or has passed, the kills and the accuracy of a run of Aimbeast. Bots can bring and take time. */
  private aimbeast({ clock, left, count }: Run): string {
    const { kills, hits, shots } = count;
    const time = (left ?? clock).toFixed(1);
    return `${time} s   ${kills} kills   ${shots ? Math.round((100 * hits) / shots) : 0}%`;
  }

  /** Writes what the screen of KovaaKs shows: the clock and the kills as they are, and the rest as it was a moment ago. */
  private kovaaks(run: Run, now: number): string {
    if (this.panel?.run !== run || now >= this.panel.until)
      this.panel = { run, until: now + 1000 * SAMPLE, text: panelOf(run.count) };
    return `${clockOf(run.left ?? 0)}   ${run.count.kills} kills   ${this.panel.text}`;
  }

  /** Draws a version. */
  private draw(scene: Scene, side: number): void {
    const { session, pictures } = this;
    const { camera } = pictures;
    const time = session.time();
    const bots = scene.tracks
      .map((_, slot) => placeAt(scene, slot, time))
      .filter((bot): bot is Shown => bot !== null);
    const eyes = eyesAt(scene, time);
    const [first, own] = [session.overviews()[0], session.overviews()[side]];
    const isAbove = session.mode() === 'above' && first && own;
    const offset = isAbove ? above(camera.offset, first, own) : this.seated(side);
    const place = plus(this.base(scene, bots, eyes), offset);
    const highest = isAbove ? own.highest : camera.highest;
    pictures.views[side].move(blocksAt(scene, time));
    pictures.views[side].draw(place, camera, {
      bots,
      field: clamp(session.mouse().field, 40, 150),
      clips: session.showsClips(),
      trails: session.showsTrails() ? time : undefined,
      highest: highest === null ? null : scene.eyes[2] + highest,
      marks: this.marks(scene, side, eyes, place),
    });
  }

  /** Returns what a picture shows besides its scene: what somebody edits, and a player who moves if the camera is not there. */
  private marks(scene: Scene, side: number, eyes: Vec3, from: Vec3): Marks | null {
    const marks = side ? null : this.grip.marks();
    const seat = scene.seat && length(scene.seat.place) ? scene.seat : null;
    if ((!seat && !scene.player.length) || length(minus(from, eyes)) < APART) return marks;
    const { lines, balls, top } = marks ?? { lines: [], balls: [], top: { lines: [], balls: [] } };
    const body = { place: plus(eyes, [0, 0, -(seat?.depth ?? 0)]), radius: seat?.radius ?? 25 };
    return { lines, balls: [...balls, { ...body, paint: PLAYER }], top };
  }

  /** Returns how far a picture is taken from where it is measured. Both start at the cameras of their games, which can be somewhere else in each. */
  private seated(side: number): Vec3 {
    const { offset } = this.pictures.camera;
    if (this.session.mode() !== 'eyes') return offset;
    const [first, own] = [0, side].map((it) => this.session.pair()?.scenes[it].seat?.place);
    return plus(minus(offset, first ?? [0, 0, 0]), own ?? [0, 0, 0]);
  }

  /** Returns the point of a scene from which the camera is measured. */
  private base(scene: Scene, bots: Shown[], eyes: Vec3): Vec3 {
    const mode = this.session.mode();
    if (mode !== 'bot') return mode === 'above' ? scene.eyes : eyes;
    const bot = bots.find(({ kind }) => !scene.bots[kind].is_helper);
    if (!bot) return this.followed ?? eyes;
    const [ahead] = axes(this.pictures.camera);
    return (this.followed = plus(bot.place, ahead, -BEHIND));
  }

  /** Moves the camera by the keys. */
  private walk(time: number): void {
    const { camera, keys } = this.pictures;
    if (!keys.size) return;
    const [ahead, right] = axes(camera);
    const way = (go: string, back: string) => Number(keys.has(go)) - Number(keys.has(back));
    const step = WALK * time * (keys.has('ShiftLeft') || keys.has('ShiftRight') ? 4 : 1);
    const flat = plus(
      plus(camera.offset, ahead, step * way('KeyW', 'KeyS')),
      right,
      step * way('KeyD', 'KeyA'),
    );
    camera.offset = plus(flat, [0, 0, 1], step * way('KeyE', 'KeyQ'));
  }

  /** Does what a key says. */
  protected press(event: KeyboardEvent): void {
    if (this.panes.isHelp() || this.panes.isExport() || this.panes.shape()) return;
    const { session, pictures } = this;
    const played = session.run();
    if (played) {
      event.preventDefault();
      if (event.code === 'Escape') played.run.end();
      else if (!event.repeat) this.hold(event.code, event.timeStamp);
      return;
    }
    if (isTyping(event) || this.edit(event)) return;
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const isOnButton =
      event.target instanceof Element && event.target.matches('button, input, summary');
    if (event.code === 'Space' && !isOnButton) {
      event.preventDefault();
      session.plays.update((plays) => !plays);
    }
    pictures.keys.add(event.code);
  }

  /** Does what a key says for the copy. Returns whether it says something. */
  private edit(event: KeyboardEvent): boolean {
    const { builder } = this;
    if (!builder.isOn()) return false;
    const isCommand = event.ctrlKey || event.metaKey;
    if (isCommand && (event.code === 'KeyY' || (event.code === 'KeyZ' && event.shiftKey))) {
      builder.redo();
    } else if (isCommand && event.code === 'KeyZ') builder.undo();
    else if (event.code === 'Delete') builder.act('remove');
    else if (event.code === 'Escape') builder.choose(null);
    else return false;
    event.preventDefault();
    return true;
  }

  /** Holds the picture with the mouse, or an item in it. */
  protected down(side: number, event: PointerEvent): void {
    if (this.session.run()) return;
    this.canvases()[side].nativeElement.setPointerCapture(event.pointerId);
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    if (!side) this.grip.down(event, this.session.showsClips());
  }

  /** Turns the camera, or drags an item. */
  protected move(side: number, event: PointerEvent): void {
    if (!event.buttons || this.session.run()) return;
    if (!side && this.grip.move(event)) return;
    const { camera } = this.pictures;
    camera.yaw += event.movementX * TURN;
    camera.pitch = clamp(camera.pitch - event.movementY * TURN, -1.57, 1.57);
  }

  /** Lets go of the picture. */
  protected up(side: number, event: PointerEvent): void {
    if (!side && !this.session.run()) this.grip.up(event);
  }

  /** Shoots, holds the sights, or begins the run with the first click. */
  protected shoot(side: number, event: MouseEvent): void {
    const played = this.session.run();
    if (played?.side !== side) return;
    if (event.button === 2) this.hold(SIGHTS, event.timeStamp);
    if (event.button !== 0) return;
    if (played.run.isOn) this.hold(FIRE, event.timeStamp);
    else void this.begin(side);
  }

  /** Holds a key or a button of the mouse in the run, from some time on. */
  private hold(key: string, when: number): void {
    this.pictures.keys.add(key);
    this.session.run()?.run.press(key, when);
  }

  /** Lets go of a button of the mouse. */
  protected lift(event: MouseEvent): void {
    if (event.button === 2) this.free(SIGHTS, event.timeStamp);
    if (event.button === 0) this.free(FIRE, event.timeStamp);
  }

  /** Lets go of a key or a button of the mouse at some time. */
  protected free(key: string, when: number): void {
    this.pictures.keys.delete(key);
    this.session.run()?.run.release(key, when);
  }

  /** Lets go of everything at some time. */
  protected freeAll(when: number): void {
    for (const key of this.pictures.keys) this.free(key, when);
  }

  /** Lets the user play a version. */
  protected async take(side: number): Promise<void> {
    this.waits.set(true);
    await this.session.take(side, () => {
      document.exitPointerLock();
      if (document.fullscreenElement) void document.exitFullscreen();
    });
  }

  /** Begins to count the time after a click, with a locked mouse and the whole screen if the browser allows them. */
  private async begin(side: number): Promise<void> {
    this.waits.set(false);
    const canvas = this.canvases()[side].nativeElement;
    const isLocked =
      (await works(canvas.requestPointerLock({ unadjustedMovement: true }))) ||
      (await works(canvas.requestPointerLock()));
    if (isLocked) await works(this.figures()[side].nativeElement.requestFullscreen());
    else {
      const hint = `Open ${location.origin} in Chrome or Edge to play.`;
      this.notice.complain(
        `This browser does not hold the mouse, so the view stops turning at the edge of the window. ${hint}`,
      );
    }
    this.session.run()?.run.start();
  }

  /** Ends the run if the browser lets go of the mouse. */
  protected release(): void {
    const run = this.session.run()?.run;
    if (!document.pointerLockElement && run?.isOn) run.end();
  }
}
