// Spawn points, waypoints and objects in shapes (docs/builder.md).

import { Component, computed, inject } from '@angular/core';

import {
  FIGURES,
  type Figure,
  type FigureKind,
  LIMITS,
  type Spread,
  type Thing,
  isFlat,
  leadable,
  nameOf,
  ownOf,
  reachOf,
  shareOf,
  spotsOf,
  spreadsOf,
  thingOf,
  tipped,
} from '../core/figure';
import { middleOf } from '../core/forming';
import { clamp, each, length, minus } from '../core/vectors';
import { Builder } from '../state/builder';
import { Notice } from '../state/notice';
import { Session } from '../state/session';
import { Corners } from './corners';
import { UpdateMap } from './update-map';
import { Wheel } from './wheel';

const SHARE = 0.4;
const STEP = 50;
const COUNT = 8;
const CORNERS = 6;
const SPEED = 800;
const SPREADS: Record<Spread, string> = { edge: 'Edge', corners: 'Corners', filled: 'Filled' };
const SIDES = ['ahead', 'right', 'up'];
const TURNS = ['roll', 'pitch', 'yaw'];
const UNITS: Record<Figure['use'], [string, string]> = {
  spawns: ['spawn point', 'spawn points'],
  path: ['waypoint', 'waypoints'],
  objects: ['object', 'objects'],
};

/** Rounds a number to what the fields show. */
const short = (value: number): number => Number(value.toFixed(2));

/** Adds shapes with points, and changes the chosen one. */
@Component({
  selector: 'app-points',
  imports: [Corners, UpdateMap, Wheel],
  templateUrl: './points.html',
  host: { class: 'flex flex-col gap-3' },
})
export class Points {
  /** The copy. */
  protected readonly builder = inject(Builder);
  /** The scenario that is shown. */
  private readonly session = inject(Session);
  /** What says why something does not work. */
  private readonly notice = inject(Notice);
  /** All shapes that somebody can choose. */
  protected readonly figures = FIGURES;
  /** The chosen shape. */
  protected readonly figure = computed(() => this.builder.formed()?.figure ?? null);
  /** Names a shape. */
  protected readonly named = nameOf;
  /** The icon of the chosen shape. */
  protected readonly icon = computed(
    () => FIGURES.find(({ kind }) => kind === this.figure()?.kind)?.icon ?? '',
  );
  /** The list of shapes. */
  protected readonly rows = computed(() =>
    this.builder.figures().map(({ figure }, at) => {
      const { length: count } = spotsOf(figure);
      return {
        at,
        name: nameOf(figure),
        icon: FIGURES.find(({ kind }) => kind === figure.kind)?.icon ?? '',
        count: `${count} ${UNITS[figure.use][count === 1 ? 0 : 1]}`,
      };
    }),
  );
  /** What the points can be. */
  protected readonly uses = computed(() => {
    const sheet = this.builder.sheet();
    return [
      { id: 'spawns' as const, name: 'Spawn points' },
      ...(sheet?.has_paths ? [{ id: 'path' as const, name: 'Waypoints' }] : []),
      ...(this.kinds().length ? [{ id: 'objects' as const, name: 'Objects' }] : []),
    ];
  });
  /** What can stand at the points. Bots have their own spawn points. */
  protected readonly kinds = computed(
    () => this.builder.sheet()?.kinds.filter(({ id }) => id !== 'bots') ?? [],
  );
  /** The object of the chosen shape, if it has some. */
  protected readonly thing = computed(() => {
    const figure = this.figure();
    return figure?.use === 'objects' ? (figure.thing ?? null) : null;
  });
  /** The kind of that object, or nothing if it is a copy of an item. */
  protected readonly kind = computed(() => {
    const { of } = this.thing() ?? {};
    return of && 'kind' in of ? of.kind : '';
  });
  /** The size and the turn of each object. */
  protected readonly each = computed(() => {
    const [thing, formed] = [this.thing(), this.builder.formed()];
    if (!thing) return [];
    const items = this.builder.sheet()?.items ?? [];
    const canSize = items.find(({ change }) => change === formed?.change)?.can_size ?? true;
    const rows = [
      { key: 'size' as const, name: 'Size', unit: 'cm', step: 10, axes: SIDES, values: thing.size },
      { key: 'turn' as const, name: 'Turn', unit: '°', step: 5, axes: TURNS, values: thing.turn },
    ];
    return rows
      .filter(({ key }) => canSize || key !== 'size')
      .map((row) => ({ ...row, values: row.values.map(short) }));
  });
  /** Whether the chosen shape lies on the ground. */
  protected readonly isLaid = computed(() => {
    const figure = this.figure();
    return !!figure && isFlat(figure.turn);
  });
  /** The original of the copy. */
  private readonly scene = computed(() => this.session.pair()?.scenes[0]);
  /** The bots that can follow waypoints. */
  protected readonly bots = computed(() => {
    const isKovaaks = this.session.pair()?.games[0] === 'KovaaKs';
    return leadable(this.builder.sheet(), this.scene(), isKovaaks);
  });
  /** Where the points of the chosen shape can be. */
  protected readonly spreads = computed(() => {
    const figure = this.figure();
    return figure ? spreadsOf(figure).map((id) => ({ id, name: SPREADS[id] })) : [];
  });
  /** What the chosen shape has a number of. */
  protected readonly counts = computed(() => {
    const figure = this.figure();
    if (!figure) return [];
    const { kind, corners, count, spread } = figure;
    const hasCorners = kind === 'polygon' || kind === 'star';
    const isFree = spread !== 'corners' || !spreadsOf(figure).includes('corners');
    return [
      ...(isFree
        ? [{ key: 'count' as const, name: 'Points', value: count, limits: LIMITS.count }]
        : []),
      ...(hasCorners
        ? [
            {
              key: 'corners' as const,
              name: kind === 'star' ? 'Tips' : 'Corners',
              value: corners,
              limits: LIMITS.corners,
            },
          ]
        : []),
    ];
  });
  /** What to know about the count of points. */
  protected readonly hint = computed(() => {
    const figure = this.figure();
    if (!figure) return '';
    const count = spotsOf(figure).length;
    const isWanted = count === figure.count;
    if (figure.spread === 'filled' && figure.use !== 'path' && !isWanted) {
      return `${count} points fit evenly.`;
    }
    const isBack = ['line', 'wave', 'spiral'].includes(figure.kind) && figure.use === 'path';
    return isBack ? 'The bot goes to the end and the same way back.' : '';
  });
  /** Whether another shape leads the bot of the chosen one. */
  protected readonly isBeaten = computed(() => {
    const [at, figure] = [this.builder.at(), this.figure()];
    const later = this.builder.figures().slice((at ?? 0) + 1);
    return later.some((it) => it.figure.use === 'path' && it.figure.bot === figure?.bot);
  });
  /** Where the chosen shape is, how large it is, and how it is turned. */
  protected readonly numbers = computed(() => {
    const figure = this.figure();
    if (!figure) return [];
    const { middle, width, height, turn } = figure;
    const sizes = figure.kind === 'line' ? [width] : [width, height];
    return [
      { key: 'middle' as const, name: 'Middle', unit: 'cm', step: 10, axes: SIDES, values: middle },
      {
        key: 'size' as const,
        name: 'Size',
        unit: 'cm',
        step: 10,
        axes: ['wide', 'high'],
        values: sizes,
      },
      {
        key: 'turn' as const,
        name: 'Turn',
        unit: '°',
        step: 5,
        axes: TURNS,
        values: turn,
      },
    ].map((row) => ({ ...row, values: row.values.map(short) }));
  });

  /** Gives the chosen shape another form, or adds a new one. */
  protected pick(kind: FigureKind): void {
    const figure = this.figure();
    if (!figure) {
      this.add(kind);
      return;
    }
    if (kind === figure.kind) return;
    const own = kind === 'own' ? ownOf(figure) : figure.own;
    const next = { ...figure, kind, own };
    const spreads = spreadsOf(next);
    this.builder.reform({
      kind,
      own,
      height: kind === 'own' ? figure.height : Math.round(figure.width * shareOf(next)),
      spread: spreads.includes(figure.spread) ? figure.spread : spreads[0],
    });
  }

  /** Adds a shape where the upper picture looks. */
  private add(kind: FigureKind): void {
    const scene = this.scene();
    const aim = scene && this.builder.aim(scene.eyes, this.session.showsClips());
    if (!aim) {
      this.notice.complain('There is nothing in front of you to put it at.');
      return;
    }
    const far = length(minus(aim.place, scene.eyes));
    const width = Math.max(2, Math.round((far * SHARE) / STEP)) * STEP;
    const form = { kind, corners: kind === 'star' ? 5 : CORNERS };
    const own = ownOf({ ...form, own: [], kind: 'circle' });
    const height = Math.round(width * shareOf({ ...form, own }));
    const middle = middleOf(aim, kind === 'line' ? 0 : height, reachOf(scene));
    this.builder.form({
      ...form,
      own,
      use: 'spawns',
      spread: 'edge',
      count: COUNT,
      middle: each(middle, Math.round),
      width,
      height,
      turn: [0, 0, Number(((aim.yaw * 180) / Math.PI).toFixed(2))],
      isOnly: !this.builder.figures().some(({ figure }) => figure.use === 'spawns'),
      bot: this.free(),
      speed: SPEED,
    });
  }

  /** Returns a bot that no shape leads yet and that can fly, if there is one. */
  private free(): string {
    const walkers = this.builder.sheet()?.walkers ?? [];
    const paths = this.builder.figures().filter(({ figure }) => figure.use === 'path');
    const led = new Set(paths.map(({ figure }) => figure.bot));
    const bots = this.bots().filter((bot) => !led.has(bot));
    return bots.find((bot) => !walkers.includes(bot)) ?? bots.at(0) ?? this.bots().at(0) ?? '';
  }

  /** Lays the chosen shape on the ground, or stands it up. */
  protected tip(): void {
    const figure = this.figure();
    if (figure) this.builder.reform(tipped(figure));
  }

  /** Makes spawn points, waypoints or objects of the points. */
  protected use(use: Figure['use']): void {
    const figure = this.figure();
    if (!figure || figure.use === use) return;
    const spreads = spreadsOf({ ...figure, use });
    const spread = spreads.includes(figure.spread) ? figure.spread : spreads[0];
    const thing = figure.thing ?? thingOf(this.kinds()[0]);
    this.builder.reform({
      use,
      spread,
      bot: figure.bot || this.free(),
      ...(use === 'objects' ? { thing } : {}),
    });
  }

  /** Changes something about the objects. */
  private remake(part: Partial<Thing>): void {
    const thing = this.thing();
    if (thing) this.builder.reform({ thing: { ...thing, ...part } });
  }

  /** Puts objects of another kind at the points. */
  protected choose(id: string): void {
    const kind = this.kinds().find((it) => it.id === id);
    if (kind) this.remake({ ...thingOf(kind), isAlong: this.thing()?.isAlong ?? false });
  }

  /** Turns the objects as the edge is there, or not. */
  protected follow(isAlong: boolean): void {
    this.remake({ isAlong, turn: [0, 0, 0] });
  }

  /** Changes the size or the turn of each object. */
  protected alter(key: 'size' | 'turn', axis: number, input: HTMLInputElement): void {
    const thing = this.thing();
    const limits = key === 'size' ? [1, LIMITS.size[1]] : [-Infinity, Infinity];
    const value = thing && this.read(input, thing[key][axis], limits);
    if (!thing || value === null) return;
    this.remake({ [key]: each(thing[key], (old, i) => (i === axis ? value : old)) });
  }

  /** Reads a number from a field. An empty one gets its old value back. */
  private read(input: HTMLInputElement, old: number, [low, high]: number[]): number | null {
    const value = clamp(input.valueAsNumber, low, high);
    if (Number.isNaN(value) || value === old) {
      input.value = String(old);
      return null;
    }
    input.value = String(value);
    return value;
  }

  /** Changes the count of the points or of the corners. */
  protected count(key: 'count' | 'corners', limits: number[], input: HTMLInputElement): void {
    const figure = this.figure();
    const value = figure && this.read(input, figure[key], limits);
    if (figure && value !== null) this.builder.reform({ [key]: Math.round(value) });
  }

  /** Changes the speed of the bot. */
  protected hasten(input: HTMLInputElement): void {
    const figure = this.figure();
    const speed = figure && this.read(input, figure.speed, [1, LIMITS.size[1]]);
    if (speed) this.builder.reform({ speed });
  }

  /** Changes where the shape is, how large it is or how it is turned. */
  protected move(key: 'middle' | 'size' | 'turn', axis: number, input: HTMLInputElement): void {
    const figure = this.figure();
    if (!figure) return;
    if (key === 'size') {
      const side = axis ? 'height' : 'width';
      const value = this.read(input, figure[side], LIMITS.size);
      if (value !== null) this.builder.reform({ [side]: value });
      return;
    }
    const value = this.read(input, figure[key][axis], [-Infinity, Infinity]);
    if (value === null) return;
    this.builder.reform({ [key]: each(figure[key], (old, i) => (i === axis ? value : old)) });
  }
}
