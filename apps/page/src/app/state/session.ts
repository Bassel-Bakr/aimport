// The scenario that is shown, and what the user does with it.

import { Service, computed, inject, signal } from '@angular/core';

import { isTicked } from '../core/choices';
import type { Change, Line, Pair, Plan } from '../core/data';
import { advice } from '../core/download';
import { overview } from '../core/measure';
import { type Count, type Mouse, Run } from '../core/run';
import type { Stretch } from '../core/stretch';
import { clamp, eyeAt, eyeOf } from '../core/vectors';
import { Builder } from './builder';
import { Catalog } from './catalog';
import { Grip } from './grip';
import { isWeb } from './link';
import { Notice } from './notice';
import { Panes } from './panes';
import { Pictures } from './pictures';
import { Server, type Wish } from './server';

const MOST_SEEDS = 2 ** 32;
const FIRES = 'fires';
const MOUSE: Mouse = { dpi: 800, cm: 40, field: 103 };

/** From where the pictures are taken. */
export type Mode = 'eyes' | 'above' | 'bot';

/** Returns a setting of the mouse that this browser remembers, or the usual one. */
const remembered = (key: keyof Mouse): number => Number(localStorage.getItem(key)) || MOUSE[key];

/** Holds the scenario that is shown and how it is shown. */
@Service()
export class Session {
  /** What converts and plays. */
  private readonly server = inject(Server);
  /** The list. */
  private readonly catalog = inject(Catalog);
  /** What says how it goes. */
  private readonly notice = inject(Notice);
  /** What is open on the page. */
  private readonly panes = inject(Panes);
  /** The pictures. */
  private readonly pictures = inject(Pictures);
  /** The copy that somebody edits. */
  private readonly builder = inject(Builder);
  /** What the mouse does with it. */
  private readonly grip = inject(Grip);
  /** The number of the scenario. */
  readonly id = signal<number | null>(null);
  /** The scenario and its conversion. */
  readonly pair = signal<Pair | null>(null);
  /** The numbers of the pictures that the server works on. */
  readonly loading = signal<number[]>([]);
  /** Whether the server is at work. */
  readonly isBusy = computed(() => this.loading().length > 0);
  /** Whether the versions belong to the scenario and everything went well. */
  readonly isReady = signal(false);
  /** Count of installed files that would be replaced. The next click does that. */
  readonly conflicts = signal(0);
  /** Seconds after which each bot dies, or 0. */
  readonly life = signal(0);
  /** The number from which all chance comes. */
  readonly seed = signal(1);
  /** The time in the pictures. */
  readonly time = signal(0);
  /** The stretch of the time that the pictures repeat, if somebody marked one. */
  readonly stretch = signal<Stretch | null>(null);
  /** Whether the time goes on. */
  readonly plays = signal(true);
  /** How fast it goes. */
  readonly speed = signal(1);
  /** Whether invisible walls and what kills or ends the run are drawn. */
  readonly showsClips = signal(false);
  /** Whether bots have trails. */
  readonly showsTrails = signal(true);
  /** From where the pictures are taken. */
  readonly mode = signal<Mode>('eyes');
  /** The mouse and the view of the player. */
  readonly mouse = signal<Mouse>({
    dpi: remembered('dpi'),
    cm: remembered('cm'),
    field: remembered('field'),
  });
  /** Whether automatic weapons of Aimbeast shoot all the time, as with its "Auto Fire". */
  readonly firesAlone = signal(localStorage.getItem(FIRES) === 'true');
  /** The run that somebody plays, and the number of its picture. */
  readonly run = signal<{ side: number; run: Run } | null>(null);
  /** The last run of each version. */
  readonly results = signal<(Count | null)[]>([null, null]);
  /** Whether scenarios are converted. */
  readonly converts = this.server.converts.asReadonly();
  /** The scenario that is shown in place of the conversion, if somebody compares two. */
  readonly other = signal<Line | null>(null);
  /** Whether there are two pictures. */
  readonly hasTwo = computed(() => this.converts() || this.other() !== null);
  /** Whether the second one is the conversion. */
  readonly showsConversion = computed(() => this.converts() && !this.other());
  /** The game of each picture. */
  readonly games = computed((): string[] => {
    const games = this.pair()?.games ?? [];
    const other = this.other();
    const second = other ? [other.game] : games.slice(1);
    return [...games.slice(0, 1), ...(this.hasTwo() ? second : [])];
  });
  /** What each picture is called next to its numbers. */
  readonly names = computed(() => {
    const other = this.other();
    return other ? [this.title(), other.name] : this.games();
  });
  /** Where a camera above each version sees all of it. */
  readonly overviews = computed(() => (this.pair()?.scenes ?? []).map(overview));
  /** Whether somebody can play. */
  readonly canPlay = computed(() => Boolean(this.pair()) && !this.isBusy() && !this.run());
  /** The name above the pictures. */
  readonly title = computed(() => {
    if (this.builder.isOn()) return this.builder.name();
    const line = this.catalog.all().find(({ id }) => id === this.id());
    return line?.name ?? (isWeb ? 'Open a scenario' : 'Choose a scenario');
  });
  /** Gets a run of a version ready. The pictures say how. */
  begin: (side: number) => void = () => undefined;
  /** Counts the questions to the server, so that late answers do not matter. */
  private asked = 0;
  /** What the first picture shows: the wish and the changes that it was played with. */
  private first = '';

  /** Connects the copy with the pictures. */
  constructor() {
    this.builder.reload = () => this.reload();
  }

  /** What the server should play. */
  get wish(): Wish {
    return { id: this.id() ?? 0, life: this.life(), seed: this.seed() };
  }

  /** The changes of the copy, if somebody edits one. */
  get plan(): Plan | undefined {
    return this.builder.isOn() ? this.builder.plan : undefined;
  }

  /** Shows a scenario, or the copy of it that somebody edits. */
  async choose(id: number): Promise<void> {
    const isNew = id !== this.id();
    const number = ++this.asked;
    this.id.set(id);
    this.conflicts.set(0);
    if (isNew) {
      this.server.choices.set({});
      this.results.set([null, null]);
      this.other.set(null);
      this.stretch.set(null);
      this.panes.place.set('stage');
    }
    this.isReady.set(false);
    const first = JSON.stringify([this.wish, this.plan]);
    this.loading.set(first === this.first ? [1] : [0, 1]);
    const work = this.showsConversion() ? 'Converting and playing' : 'Playing';
    this.notice.say(`${work}. Some scenarios take a few seconds.`);
    try {
      const pair = await this.server.play(this.wish, this.plan, this.other()?.id);
      if (number !== this.asked) return;
      this.loading.set([]);
      this.first = first;
      this.show(pair, isNew);
    } catch (error) {
      if (number !== this.asked) return;
      this.loading.set([]);
      this.grip.settle();
      if (this.builder.isOn() && error instanceof Error) this.builder.refuse(error.message);
      else this.notice.complain(error);
    }
  }

  /** Shows a scenario, and gets a run of it ready. */
  async play(id: number): Promise<void> {
    if (id !== this.id() || !this.isReady()) await this.choose(id);
    if (id !== this.id() || !this.isReady() || !this.canPlay()) return;
    this.panes.place.set('stage');
    this.begin(0);
  }

  /** Shows the scenario and its conversion. */
  private show(pair: Pair, isNew: boolean): void {
    const isCopy = this.builder.isOn();
    if (!isCopy || isNew) this.time.set(0);
    pair.scenes.forEach((scene, i) => this.pictures.views[i]?.load(scene));
    this.pair.set(pair);
    if (isCopy) this.builder.accept(pair);
    this.grip.settle();
    const isFromAbove = pair.offers.some(({ key }) => key === 'touch');
    if (isNew) this.aim(isFromAbove ? 'above' : 'eyes');
    const waits = pair.scenes[0].bots.some((bot) => bot.waits) && !this.life();
    const hint = ' Its bots wait for the first hit, which they get after a second here.';
    const [, name] = pair.names;
    const second = this.other() ? 'The lower picture shows' : 'The conversion is called';
    const text = name ? `${second} “${name}”.` : 'This is how it plays while nobody shoots.';
    this.notice.say(text + (waits ? hint : ''));
    if (isCopy) this.builder.warn();
    this.isReady.set(true);
  }

  /** Shows the scenario again with other settings. */
  reload(): void {
    const id = this.id();
    if (id !== null) void this.choose(id);
  }

  /** Shows another scenario in place of the conversion, or no longer. */
  compare(line: Line): void {
    this.other.set(line.id === this.other()?.id ? null : line);
    this.results.update(([mine]) => [mine, null]);
    this.panes.place.set('stage');
    this.reload();
  }

  /** Converts scenarios from now on, or shows them alone. */
  setConverts(isOn: boolean): void {
    this.other.set(null);
    this.server.setConverts(isOn);
    this.reload();
  }

  /** Ticks a choice for the conversion, or not. All others stay as they are. */
  setChoice(key: string, isOn: boolean): void {
    this.server.choices.update((choices) => ({ ...choices, [key]: isOn }));
    this.reload();
  }

  /** Has the bots die after some seconds, or not. */
  setLife(life: number): void {
    this.life.set(life);
    this.reload();
  }

  /** Lets all chance come from another number. */
  setSeed(seed: number): void {
    const whole = Math.floor(seed);
    this.seed.set(whole >= 0 && whole < MOST_SEEDS ? whole : 1);
    this.reload();
  }

  /** Lets all chance come from any other number. */
  reseed(): void {
    this.setSeed(Math.random() * MOST_SEEDS);
  }

  /** Turns "Auto Fire" on or off, and remembers it. */
  setFiresAlone(isOn: boolean): void {
    localStorage.setItem(FIRES, String(isOn));
    this.firesAlone.set(isOn);
  }

  /** Changes a setting of the mouse, and remembers it. */
  setMouse(key: keyof Mouse, input: HTMLInputElement): void {
    if (!input.value || !input.checkValidity()) {
      input.value = String(this.mouse()[key]);
      return;
    }
    localStorage.setItem(key, input.value);
    this.mouse.update((mouse) => ({ ...mouse, [key]: Number(input.value) }));
  }

  /** Begins to edit a copy of a scenario, or of the one that is shown. */
  edit(wanted = this.id()): void {
    const line = this.catalog.all().find(({ id }) => id === wanted);
    if (!line) return;
    this.builder.start(line);
    void this.choose(line.id);
    this.panes.place.set('list');
  }

  /** Adds changes to the copy that is open, or to a new one, as one step, and shows it from its start. */
  change(changes: Change[]): void {
    if (!this.builder.isOn()) this.edit();
    this.builder.rebuild(changes);
    this.stretch.set(null);
  }

  /** Shows a scenario of the list, also from a copy, whose changes the browser keeps. */
  visit(id: number): void {
    if (this.builder.isOn()) this.builder.close();
    void this.choose(id);
  }

  /** Goes back from the copy to the list. */
  leave(): void {
    this.builder.close();
    this.reload();
  }

  /** Has the browser save the conversion. */
  async download(): Promise<void> {
    const id = this.id();
    if (id === null) return;
    this.isReady.set(false);
    this.notice.say('Writing the files.');
    try {
      this.notice.say(advice(await this.server.download(id)));
    } catch (error) {
      this.notice.complain(error);
    }
    this.isReady.set(true);
  }

  /** Opens files. Shows the last scenario among them, or the current one again if it may have needed them. */
  async open(files: Iterable<File>): Promise<void> {
    this.notice.say('Opening the files.');
    const line = await this.catalog.open(files);
    if (this.notice.isWrong()) return;
    const id = line?.id ?? this.id();
    if (id === null) this.notice.say('Now open the scenario that needs these files.');
    else void this.choose(id);
  }

  /** Installs the conversion. Files that would be replaced need a second click. */
  async install(): Promise<void> {
    const id = this.id();
    if (id === null) return;
    this.isReady.set(false);
    try {
      const { written, existing, backup } = await this.server.install(id, this.conflicts() > 0);
      if (id !== this.id()) return;
      this.conflicts.set(existing.length);
      const old = backup ? ` The old ones are in ${backup}.` : '';
      this.notice.say(
        existing.length
          ? `${existing.length} installed files are different. Press Replace to back them up and replace them.`
          : `Installed ${written.length} files.${old}`,
      );
    } catch (error) {
      this.notice.complain(error);
    }
    this.isReady.set(true);
  }

  /** Puts the camera somewhere. */
  aim(mode: Mode): void {
    this.mode.set(mode);
    const scene = this.pair()?.scenes[0];
    if (!scene) return;
    const seat = mode === 'eyes' ? scene.seat : null;
    const eye = seat ? eyeAt(seat.turns) : { roll: 0, ...eyeOf(scene.ahead) };
    const camera = Object.assign(this.pictures.camera, eye);
    camera.offset = seat ? [...seat.place] : [0, 0, 0];
    camera.highest = null;
    if (mode !== 'above') return;
    const { offset, highest } = overview(scene);
    camera.offset = offset;
    camera.pitch = -Math.PI / 2 + 0.001;
    camera.highest = highest;
  }

  /** Gets a run of a version ready. The page calls back when it is over. */
  async take(side: number, over: () => void): Promise<void> {
    const scene = this.pair()?.scenes[side];
    const { id } = this.wish;
    if (!scene) return;
    this.loading.set([side]);
    this.notice.say('Getting the run ready.');
    try {
      const other = side ? this.other() : null;
      const begin = other
        ? await this.server.start({ ...this.wish, id: other.id }, 0)
        : await this.server.start(this.wish, side, this.plan);
      const done = (count: Count | null, message?: string) => {
        this.run.set(null);
        over();
        if (count && id === this.id()) {
          this.results.update((results) => results.with(side, { ...count }));
          this.panes.showRuns();
        }
        if (message) this.notice.complain(message);
        else this.notice.say('The run is over. “Playing” shows your last runs.');
      };
      const { views, keys } = this.pictures;
      const mouse = { ...this.mouse(), field: clamp(this.mouse().field, 40, 150) };
      const tell = (run: number, turn: object) => this.server.turn(run, turn);
      const leaps = side === 1 && !other && isTicked(this.pair()?.offers ?? [], 'leap');
      const fires = this.firesAlone() && this.games()[side] === 'Aimbeast';
      const setup = { view: views[side], scene, begin, tell, keys, mouse, leaps, fires, done };
      this.run.set({ side, run: new Run(setup) });
      this.notice.say('Click into the picture to start.');
    } catch (error) {
      this.notice.complain(error);
    }
    this.loading.set([]);
  }
}
