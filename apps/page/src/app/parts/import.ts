// Turns a picture, an SVG or text into something in the map of a copy (docs/builder.md).

import { DecimalPipe } from '@angular/common';
import {
  Component,
  type ElementRef,
  afterNextRender,
  computed,
  inject,
  linkedSignal,
  signal,
  viewChild,
} from '@angular/core';

import type { Change } from '../core/data';
import { type Drawing, drawFile, drawText } from '../core/drawing';
import {
  type Frame,
  coatsOf,
  lengthOf,
  middleOf,
  placeAt,
  roundTrip,
  strip,
} from '../core/forming';
import {
  type Spot,
  boundsOf,
  boxOf,
  cut,
  outline,
  partsOf,
  sortColours,
  spread,
  thin,
  toleranceOf,
} from '../core/shape';
import { type Vec3, each, length, minus } from '../core/vectors';
import { Builder } from '../state/builder';
import { Panes } from '../state/panes';
import { Session } from '../state/session';

/** What a shape becomes. */
type Kind = 'prop' | 'path' | 'spawns';

const FONTS = [
  { name: 'Sans', font: '"Geist Variable", sans-serif' },
  { name: 'Serif', font: 'Georgia, serif' },
  { name: 'Mono', font: 'ui-monospace, Consolas, monospace' },
  { name: 'Narrow', font: 'Impact, "Arial Narrow", sans-serif' },
];
const SHARE = 0.6;
const STEP = 50;
const ROOM = 5;
const LINE_WIDTH = 6;
const LINE_COLOUR = 'ffffff';
const MARGIN = 0.06;

/** Rounds a point to a tenth of a millimetre. */
const rounded = (place: Vec3): Vec3 => each(place, (value) => Math.round(value * 100) / 100);

/** Writes a line for a picture. */
const written = (line: Spot[]): string =>
  `M${line.map(([x, y]) => `${x.toFixed(1)} ${y.toFixed(1)}`).join('L')}`;

/** Asks for a picture or text and what it becomes, and shows what somebody gets. */
@Component({
  selector: 'app-import',
  imports: [DecimalPipe],
  templateUrl: './import.html',
})
export class Import {
  /** The copy that somebody edits. */
  protected readonly builder = inject(Builder);
  /** The scenario that is shown. */
  private readonly session = inject(Session);
  /** What is open. */
  private readonly panes = inject(Panes);
  /** The dialog. */
  private readonly box = viewChild.required<ElementRef<HTMLDialogElement>>('box');
  /** The fonts for text. */
  protected readonly fonts = FONTS;
  /** What a shape can become. */
  protected readonly kinds: { kind: Kind; name: string; icon: string }[] = [
    { kind: 'prop', name: 'Prop', icon: 'icon-[lucide--box]' },
    { kind: 'path', name: 'Path', icon: 'icon-[lucide--route]' },
    { kind: 'spawns', name: 'Spawn points', icon: 'icon-[lucide--map-pin]' },
  ];
  /** Whether the shape is text. */
  protected readonly isText = signal(false);
  /** The text. */
  protected readonly text = signal('AIM');
  /** The font of the text. */
  protected readonly font = signal(FONTS[0].font);
  /** The colour of the text. */
  protected readonly colour = signal('#ffffff');
  /** The name of the file. */
  protected readonly name = signal('');
  /** What is in the file. */
  private readonly drawn = signal<Drawing | null>(null);
  /** What went wrong with the file. */
  protected readonly problem = signal('');
  /** What somebody imports. */
  protected readonly drawing = computed(() => {
    if (!this.isText()) return this.drawn();
    return this.text().trim() ? drawText(this.text(), this.font(), this.colour()) : null;
  });
  /** The scenario of the copy. */
  private readonly scene = computed(() => this.session.pair()?.scenes[0]);
  /** The names of both games, the one of the copy first. */
  protected readonly games = computed((): string[] => this.session.pair()?.games ?? []);
  /** How many colours the map has room for, or nothing if it cannot have shapes and paths. */
  protected readonly room = computed(() => this.builder.sheet()?.colours ?? null);
  /** What the shape becomes. */
  protected readonly kind = linkedSignal((): Kind => (this.room() === null ? 'spawns' : 'prop'));
  /** The largest number of colours that somebody wants. */
  protected readonly most = linkedSignal(() => this.room() ?? 0);
  /** Whether the background is no part of the shape. */
  protected readonly isCutOut = signal(true);
  /** How closely the shape follows the picture, in percent. */
  protected readonly detail = signal(60);
  /** Whether only the front is there. */
  protected readonly isFlat = linkedSignal(() => this.isFixed());
  /** How thick the shape is. */
  protected readonly thickness = signal(10);
  /** Whether the player always stays at the same place. */
  protected readonly isFixed = computed(() => this.scene()?.is_fixed ?? false);
  /** The bots that can get a path. */
  protected readonly bots = computed(() => {
    const bots = this.scene()?.bots.filter((bot) => !bot.is_helper) ?? [];
    return [...new Set(bots.map(({ name }) => name))];
  });
  /** The bot that gets the path. */
  protected readonly bot = linkedSignal(() => this.bots().at(0) ?? '');
  /** The speed of the bot. */
  protected readonly speed = signal(800);
  /** Whether the end of a line leads straight back to its start. */
  protected readonly isRound = signal(false);
  /** Whether the player sees the path. */
  protected readonly isDrawn = signal(false);
  /** The distance between two spawn points. */
  protected readonly gap = signal(100);
  /** Where the upper picture looked when the dialog was opened. */
  private readonly aim = this.builder.aim(this.eyes(), this.session.showsClips());
  /** How wide the shape is in the map. */
  protected readonly width = signal(this.firstWidth());

  /** The cells, sorted into colours. */
  protected readonly grid = computed(() => {
    const raster = this.drawing()?.raster;
    const most = this.kind() === 'prop' ? this.most() : 1;
    return raster ? sortColours(raster, most, this.isCutOut()) : null;
  });
  /** How closely the shape follows the picture, from 0 to 1. */
  private readonly share = computed(() => this.detail() / 100);
  /** The areas of all colours. */
  protected readonly parts = computed(() => {
    const grid = this.grid();
    return grid ? partsOf(grid, this.share()) : [];
  });
  /** Whether the shape is a line that ends somewhere else than it begins. */
  protected readonly isOpen = computed(() => {
    const drawing = this.drawing();
    return !!drawing?.line && !drawing.isClosed;
  });
  /** The closed line along which the bot goes. */
  private readonly line = computed((): Spot[] => {
    const [grid, drawing] = [this.grid(), this.drawing()];
    if (!grid || !drawing) return [];
    const { line, isClosed } = drawing;
    if (!line) return outline(grid, this.share());
    const whole = isClosed ? [...line, line[0]] : line;
    const thinned = thin(whole, toleranceOf(this.share(), grid));
    return isClosed ? thinned.slice(0, -1) : roundTrip(thinned, this.isRound());
  });
  /** The corners of the box around the shape. */
  private readonly bounds = computed((): [Spot, Spot] => {
    const grid = this.grid();
    if (this.kind() === 'path') return boxOf(this.line());
    return grid ? boundsOf(grid) : boxOf([]);
  });
  /** Centimetres of a cell. */
  private readonly size = computed(() => {
    const [low, high] = this.bounds();
    return this.width() / Math.max(high[0] - low[0], 1);
  });
  /** Where the spawn points are in the picture. */
  protected readonly spots = computed(() => {
    const grid = this.grid();
    return grid && this.kind() === 'spawns' ? spread(grid, this.gap() / this.size()) : [];
  });
  /** How much the shape needs in front of a wall. */
  private readonly space = computed(() => {
    if (this.kind() === 'prop') {
      return this.aim?.isTop ? 0 : ROOM + (this.isFlat() ? 0 : this.thickness());
    }
    const bots = this.scene()?.bots ?? [];
    return ROOM + Math.max(0, ...bots.map(({ radius, height }) => Math.max(radius, height / 2)));
  });
  /** Where the shape stands in the map. */
  private readonly frame = computed((): Frame | null => {
    if (!this.aim) return null;
    const [low, high] = this.bounds();
    const size = this.size();
    return {
      middle: middleOf(this.aim, (high[1] - low[1]) * size, this.space()),
      yaw: this.aim.yaw,
      size,
      centre: [(low[0] + high[0]) / 2, (low[1] + high[1]) / 2],
    };
  });
  /** The mesh. */
  private readonly coats = computed(() => {
    const frame = this.frame();
    if (!frame || this.kind() !== 'prop') return [];
    return coatsOf(this.parts(), frame, this.isFlat() ? 0 : this.thickness());
  });
  /** Count of the corners of the mesh, and of those that it would have with all faces. */
  protected readonly corners = computed(() => {
    const frame = this.frame();
    const whole = frame && this.isFlat() ? coatsOf(this.parts(), frame, 1) : [];
    return [this.coats(), whole].map((coats) =>
      coats.reduce((sum, coat) => sum + coat.corners.length, 0),
    );
  });
  /** How often the bot turns, and the seconds of a round. */
  protected readonly round = computed(() => {
    const line = this.line();
    return { turns: line.length, time: (lengthOf(line) * this.size()) / this.speed() };
  });
  /** What the picture of the result shows. */
  protected readonly preview = computed(() => {
    const [low, high] = this.bounds();
    const edge = MARGIN * Math.max(high[0] - low[0], high[1] - low[1], 1);
    const [left, top] = [low[0] - edge, low[1] - edge];
    const view = [left, top, high[0] - low[0] + 2 * edge, high[1] - low[1] + 2 * edge];
    const isPath = this.kind() === 'path';
    return {
      view: view.join(' '),
      parts: isPath ? [] : this.parts().map((part) => this.triangles(part.colour, part.areas)),
      line: isPath && this.line().length ? `${written(this.line())}Z` : '',
      start: isPath ? this.line().at(0) : undefined,
      dot: Math.max(edge / 4, 2),
      radius: Math.min(this.gap() / this.size() / 3, edge),
    };
  });
  /** What changes in the copy, or nothing if something is missing. */
  protected readonly result = computed((): Change[] => {
    const frame = this.frame();
    if (!frame) return [];
    if (this.kind() === 'prop') {
      const coats = this.coats().map((coat) => ({ ...coat, corners: coat.corners.map(rounded) }));
      return coats.length ? [{ do: 'shape', coats }] : [];
    }
    const at = (spot: Spot): Vec3 => rounded(placeAt(frame, spot));
    if (this.kind() === 'spawns') {
      return this.spots().length ? [{ do: 'spawns', places: this.spots().map(at) }] : [];
    }
    const line = this.line();
    if (line.length < 3 || !this.bot()) return [];
    const path: Change = {
      do: 'path',
      bot: this.bot(),
      points: line.map(at),
      speed: this.speed(),
    };
    if (!this.isDrawn()) return [path];
    const drawn = strip(line, frame, LINE_COLOUR, LINE_WIDTH);
    return [{ do: 'shape', coats: [{ ...drawn, corners: drawn.corners.map(rounded) }] }, path];
  });

  /** What helps if nothing is left of the shape. */
  protected readonly advice = computed(() => {
    if (this.kind() === 'prop' && !this.room()) {
      return 'No surface of this map is free for a colour.';
    }
    return this.kind() === 'spawns'
      ? 'Try it with a smaller distance.'
      : 'Try it with the background or with more detail.';
  });

  /** Opens the dialog above everything else. */
  constructor() {
    afterNextRender(() => this.box().nativeElement.showModal());
  }

  /** Returns the eyes of the player. */
  private eyes(): Vec3 {
    return this.scene()?.eyes ?? [0, 0, 0];
  }

  /** Returns a width that fills a good part of what the player sees. */
  private firstWidth(): number {
    const far = this.aim ? length(minus(this.aim.place, this.eyes())) : 0;
    return Math.max(1, Math.round((far * SHARE) / STEP)) * STEP;
  }

  /** Draws the triangles of a colour. */
  private triangles(colour: string, areas: Spot[][][]): { colour: string; path: string } {
    const all = areas.flatMap((area) => {
      const [spots, triangles] = cut(area);
      return triangles.map((triangle) => `${written(triangle.map((i) => spots[i]))}Z`);
    });
    return { colour: `#${colour}`, path: all.join('') };
  }

  /** Reads a file. */
  protected async open(files: FileList | null | undefined): Promise<void> {
    const file = files?.[0];
    if (!file) return;
    this.isText.set(false);
    this.problem.set('');
    try {
      this.drawn.set(await drawFile(file));
      this.name.set(file.name);
    } catch (error) {
      this.problem.set(error instanceof Error ? error.message : String(error));
    }
  }

  /** Takes a file that somebody drops. */
  protected drop(event: DragEvent): void {
    event.preventDefault();
    void this.open(event.dataTransfer?.files);
  }

  /** Changes a length, or shows the old one again if the new one makes no sense. */
  protected change(
    what: 'width' | 'thickness' | 'speed' | 'gap' | 'most',
    input: HTMLInputElement,
  ): void {
    const [low, high] = [Number(input.min), Number(input.max || Infinity)];
    const value = input.valueAsNumber;
    if (value >= low && value <= high) this[what].set(value);
    input.value = String(this[what]());
  }

  /** Puts the shape into the map. */
  protected add(): void {
    this.builder.put(...this.result());
    this.close();
  }

  /** Closes the dialog. */
  protected close(): void {
    this.box().nativeElement.close();
  }

  /** Forgets the dialog after it was closed. */
  protected leave(): void {
    this.panes.isImport.set(false);
  }
}
