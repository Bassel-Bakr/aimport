// Turns a picture, an SVG or text into something in the map of a copy (docs/builder.md).

import { DecimalPipe } from '@angular/common';
import {
  Component,
  type ElementRef,
  type WritableSignal,
  afterNextRender,
  computed,
  effect,
  inject,
  linkedSignal,
  signal,
  untracked,
  viewChild,
} from '@angular/core';

import type { Change, Item } from '../core/data';
import { type Drawing, drawAgain, drawFile, drawText, pictureOf, smallOf } from '../core/drawing';
import { leadable, reachOf } from '../core/figure';
import {
  type Stand,
  type View,
  cornersOf,
  filled,
  refitted,
  shownOf,
  spanning,
  whole,
  within,
  zoomOf,
} from '../core/framing';
import {
  type Aim,
  type Box,
  type Frame,
  ROOM,
  boxAround,
  carried,
  coatsOf,
  inPlaceOf,
  lengthOf,
  middleOf,
  photoCoats,
  placeAt,
  plain,
  roundTrip,
  sideOf,
  strip,
  upright,
} from '../core/forming';
import {
  type Area,
  type Raster,
  type Spot,
  boundsOf,
  boxOf,
  cut,
  cutOut,
  cutOutPart,
  isFull,
  isSoft,
  silhouette,
  sortColours,
  spread,
  without,
} from '../core/shape';
import { FIRST, type Make, type ShapeKind, type Source, isPhoto, noteOf } from '../core/source';
import { FINEST, Tracing, closest, outline, thinner, toleranceOf, tour } from '../core/tracing';
import { boxOfLabels, placed } from '../core/labels';
import { type Vec3, each, length, minus } from '../core/vectors';
import { Builder } from '../state/builder';
import { Panes } from '../state/panes';
import { Notice } from '../state/notice';
import { Photos, type Step } from '../state/photos';
import { Session } from '../state/session';
import { Cropper } from './cropper';
import { Hint } from './hint';
import { UpdateMap } from './update-map';
import { Wheel } from './wheel';

const FONTS = [
  { name: 'Sans', font: '"Geist Variable", sans-serif' },
  { name: 'Serif', font: 'Georgia, serif' },
  { name: 'Mono', font: 'ui-monospace, Consolas, monospace' },
  { name: 'Narrow', font: 'Impact, "Arial Narrow", sans-serif' },
];
const SHARE = 0.6;
const STEP = 50;
const ROW = 20;
const GAP_STEP = 10;
const FEWEST = 3;
const LINE_WIDTH = 6;
const MARGIN = 0.06;
const WORDS = {
  add: {
    title: 'Import a shape',
    about: 'A picture, an SVG or text. It lands where the upper picture looks.',
    button: 'Add to the map',
    icon: 'icon-[lucide--plus]',
  },
  edit: {
    title: 'Edit a shape',
    about: 'It stays where it is in the map.',
    button: 'Apply',
    icon: 'icon-[lucide--check]',
  },
  replace: {
    title: 'Replace a wall',
    about: 'The shape takes its place. The wall stays there, solid but invisible.',
    button: 'Replace the wall',
    icon: 'icon-[lucide--replace]',
  },
};
const WIDTHS: Record<ShapeKind, string> = {
  prop: 'How wide the shape is in the map.',
  path: 'How wide the path is in the map. A wider one is longer, so a round takes more time at the same speed.',
  spawns:
    'How wide the word or picture is in the map. A wider one has room for more spawn points at the same distance.',
};
const HEIGHT =
  'How high it is in the map. The chain keeps the ratio to the width. Without it, the frame gets another shape and the picture in it is cut, but never stretched.';
const GAP =
  'How far each spawn point is from its neighbours. With less distance there are more of them, and the shape is easier to recognise. Parts that are much thinner than the distance can stay empty.';

const MADE =
  'Shades are for photos and everything else with soft colours. The light of KovaaKs makes them from a few tints. A theme of the game replaces the colours of both. Text labels keep their colours and need no free surface, but many of them slow the game down a lot.';
const LABELS =
  'The largest number of text labels. Large ones fill even areas, and small ones show details. More of them look better, but slow the game down.';
const FINENESS =
  'The largest number of vertices of the photo. Parts with many details get most of them. The slider has the usual numbers, but any number works. More of them make the file larger, which then takes longer to load.';
const RANGES = {
  vertices: [30, 30_000],
  fineness: [2000, 200_000],
  labels: [100, 10_000],
} as const;
const MOST_TINTS = 7;
const CELLS_EACH = 13;
const FEWEST_CELLS = 60_000;
const MOST_CELLS = 2_500_000;
const NEAR = 4_000_000;
const BYTES_EACH = 80;
const BYTES_OF_LABEL = 695;
const MANY_LABELS = 600;
const FEW_SIGNS = 160_000;
const MANY_SIGNS = 650_000;
const VERTICES =
  'The largest number of vertices of the shape. The page leaves out what matters least until it fits. More of them show finer details, but make the file larger, and a large file makes each restart of a run hitch.';
const TURNS =
  'The largest number of turns on the way around the shape. More of them follow it more closely, but a fast bot cannot take turns that are close to each other.';

/** Rounds a point to a tenth of a millimetre. */
const rounded = (place: Vec3): Vec3 => each(place, (value) => Math.round(value * 100) / 100);

/** Writes a line for a picture. */
const written = (line: Spot[]): string =>
  `M${line.map(([x, y]) => `${x.toFixed(1)} ${y.toFixed(1)}`).join('L')}`;

/** Draws the triangles of an area. */
function triangles(area: Area): string {
  const [spots, all] = cut(area);
  return all.map((triangle) => `${written(triangle.map((i) => spots[i]))}Z`).join('');
}

/** Asks for a picture or text and what it becomes, and shows what somebody gets. */
@Component({
  selector: 'app-import',
  imports: [Cropper, DecimalPipe, Hint, UpdateMap, Wheel],
  templateUrl: './import.html',
})
export class Import {
  /** The copy that somebody edits. */
  protected readonly builder = inject(Builder);
  /** The scenario that is shown. */
  private readonly session = inject(Session);
  /** What says that something does not work. */
  private readonly notice = inject(Notice);
  /** What is open. */
  private readonly panes = inject(Panes);
  /** The dialog. */
  private readonly box = viewChild.required<ElementRef<HTMLDialogElement>>('box');
  /** What the width is. */
  protected readonly widths = WIDTHS;
  /** What the height is. */
  protected readonly heights = HEIGHT;
  /** What the distance is. */
  protected readonly gaps = GAP;
  /** What finds the triangles of photos. */
  protected readonly photos = inject(Photos);
  /** Where the photo is shown. */
  private readonly canvas = viewChild<ElementRef<HTMLCanvasElement>>('canvas');
  /** What a prop is made of. */
  protected readonly makes = MADE;
  /** What the number of vertices is. */
  protected readonly finer = computed(
    () => ({ vertices: VERTICES, fineness: FINENESS, labels: LABELS })[this.amount()],
  );
  /** What the number of turns is. */
  protected readonly bends = TURNS;
  /** The scenario of the copy. */
  private readonly scene = computed(() => this.session.pair()?.scenes[0]);
  /** The shape that somebody edits, if it is no new one. */
  private readonly root = ['edit', 'bring'].includes(this.panes.shape() ?? '')
    ? this.builder.root()
    : null;
  /** Whether it only comes to where the upper picture looks, without the dialog. */
  private readonly isBrought = this.panes.shape() === 'bring';
  /** The settings that it was made with. */
  private readonly last = this.root?.source;
  /** The wall that the shape replaces. */
  private readonly block = this.panes.shape() === 'replace' ? this.builder.chosen() : null;
  /** What the dialog says. */
  protected readonly words = WORDS[this.last ? 'edit' : this.block ? 'replace' : 'add'];
  /** The side of it that the player sees. */
  private readonly side = this.block && sideOf(this.block, this.eyes());
  /** The width and height of the wall whose place the shape has. */
  protected readonly wall = this.last?.wall ?? this.side?.wall ?? null;
  /** The fonts for text. */
  protected readonly fonts = FONTS;
  /** What a shape can become. */
  protected readonly kinds: { kind: ShapeKind; name: string; icon: string }[] = [
    { kind: 'prop', name: 'Prop', icon: 'icon-[lucide--box]' },
    { kind: 'path', name: 'Path', icon: 'icon-[lucide--route]' },
    { kind: 'spawns', name: 'Spawn points', icon: 'icon-[lucide--map-pin]' },
  ];
  /** What a prop can be made of. */
  protected readonly materials: { made: Make; name: string }[] = [
    { made: 'areas', name: 'Flat colours' },
    { made: 'shades', name: 'Shades' },
    { made: 'labels', name: 'Text labels' },
  ];
  /** Whether the shape is text. */
  protected readonly isText = signal(this.last?.isText ?? false);
  /** The text. */
  protected readonly text = signal(this.last?.text ?? 'AIM');
  /** The name of its font. */
  protected readonly font = signal(this.last?.font ?? 'Mono');
  /** The colour of the text. */
  protected readonly colour = signal(this.last?.colour ?? '#ffffff');
  /** The colours that replace those of the picture. */
  private readonly paints = signal(this.last?.paints ?? {});
  /** The name of the file. */
  protected readonly name = signal(this.last?.name ?? '');
  /** Whether the picture shows the triangles of the mesh. */
  protected readonly showsTriangles = signal(false);
  /** What is in the file. */
  private readonly drawn = signal<Drawing | null>(null);
  /** What went wrong with the file. */
  protected readonly problem = signal('');
  /** What somebody imports. */
  protected readonly drawing = computed(() => {
    if (!this.isText()) return this.drawn();
    const { font } = FONTS.find(({ name }) => name === this.font()) ?? FONTS[0];
    return this.text().trim() ? drawText(this.text(), font, this.colour()) : null;
  });
  /** What makes it another picture, which begins without zoom. */
  private readonly subject = computed(() =>
    this.isText() ? `${this.font()} ${this.text()}` : this.drawn(),
  );
  /** Whether width and height change without each other. */
  protected readonly isFree = signal(false);
  /** How many times as wide as high somebody wants the frame, or nothing if it follows the picture. */
  private readonly ratio = this.keptFor(this.last?.ratio ?? null, () => this.isFree());
  /** Which part of the picture somebody wants in the frame, or nothing if nobody has said that. */
  private readonly view = this.keptFor(this.last?.view ?? null, () => false);
  /** The names of both games, the one of the copy first. */
  protected readonly games = computed((): string[] => this.session.pair()?.games ?? []);
  /** Whether the copy is one of KovaaKs. */
  protected readonly isKovaaks = computed(() => this.games()[0] === 'KovaaKs');
  /** How many colours the map has room for, or nothing if it cannot have shapes. */
  protected readonly room = computed(() => {
    const free = this.builder.sheet()?.colours ?? null;
    return free === null ? null : free + this.freed();
  });
  /** What the shape becomes. */
  protected readonly kind = linkedSignal((): ShapeKind =>
    this.room() === null ? 'spawns' : (this.last?.kind ?? 'prop'),
  );
  /** What the shape cannot become here. */
  protected readonly missing = computed((): ShapeKind[] => [
    ...(this.room() === null ? (['prop'] as const) : []),
    ...(this.builder.sheet()?.has_paths ? [] : (['path'] as const)),
  ]);
  /** The largest number of colours that somebody wants. */
  protected readonly most = linkedSignal(() => {
    const room = this.room() ?? 0;
    return Math.min(this.last?.kind === 'prop' ? this.last.most : room, room);
  });
  /** What the light of the game makes of colours. */
  protected readonly light = computed(() => this.builder.sheet()?.light ?? null);
  /** Whether the picture is another one than last time. */
  private readonly isNew = signal(!this.last);
  /** What a prop is made of. */
  protected readonly made = linkedSignal((): Make => {
    if (!this.isNew() && this.last) return this.last.made;
    if (this.room() === 0) return 'labels';
    const raster = this.drawn()?.raster;
    return raster && isSoft(raster) ? 'shades' : 'areas';
  });
  /** Whether the shape is a photo. */
  protected readonly isPhoto = computed(
    () =>
      this.kind() === 'prop' &&
      !this.isText() &&
      this.made() === 'shades' &&
      !!this.light() &&
      !!this.room(),
  );
  /** Whether the shape is made of text labels. */
  protected readonly isLabels = computed(
    () =>
      this.kind() === 'prop' && !this.isText() && this.made() === 'labels' && this.room() !== null,
  );
  /** Whether workers look for the best version of the shape. */
  protected readonly isSearched = computed(() => this.isPhoto() || this.isLabels());
  /** What says how detailed the shape is. */
  protected readonly amount = computed(() => {
    if (this.isLabels()) return 'labels';
    return this.isPhoto() ? 'fineness' : 'vertices';
  });
  /** How detailed somebody wants it. */
  protected readonly wanted = computed(() => this[this.amount()]());
  /** The picture of a photo as an address that needs little space, the one from before if it is the same photo. */
  private readonly compact = computed(() => {
    if (!this.isNew() && this.last && isPhoto(this.last)) return this.last.picture;
    const drawn = this.drawn();
    if (!drawn) return '';
    return this.isNear()
      ? smallOf(drawn.part(this.edges(), NEAR), true)
      : smallOf(drawn.raster, false);
  });
  /** The largest number of vertices of a photo. */
  protected readonly fineness = signal(this.last?.fineness ?? FIRST.fineness);
  /** The largest number of text labels. */
  protected readonly labels = signal(this.last?.labels ?? FIRST.labels);
  /** Whether the background is no part of the shape. A wall has no holes, so there it is one. */
  protected readonly isCutOut = signal(this.last?.isCutOut ?? !this.wall);
  /** The largest number of vertices of the mesh. */
  protected readonly vertices = signal(this.last?.vertices ?? FIRST.vertices);
  /** The largest number of turns of the path. */
  protected readonly turns = signal(this.last?.turns ?? FIRST.turns);
  /** Whether only the front is there. */
  protected readonly isFlat = linkedSignal(() => this.last?.isFlat ?? this.isFixed());
  /** How thick the shape is. */
  protected readonly thickness = signal(this.last?.thickness ?? 10);
  /** How thick it really is. */
  private readonly depth = computed(() =>
    this.isFlat() || this.isSearched() ? 0 : this.thickness(),
  );
  /** Whether the player always stays at the same place. */
  protected readonly isFixed = computed(() => this.scene()?.is_fixed ?? false);
  /** The bots that can get a path. */
  protected readonly bots = computed(() =>
    leadable(this.builder.sheet(), this.scene(), this.isKovaaks()),
  );
  /** The bots that cannot fly along it. */
  private readonly walkers = computed(() => this.builder.sheet()?.walkers ?? []);
  /** Whether the bot of the path is one of them. */
  protected readonly isWalking = computed(() => this.walkers().includes(this.bot()));
  /** The bot that gets the path. */
  protected readonly bot = linkedSignal(() => {
    const bots = this.bots();
    const best = bots.find((bot) => !this.walkers().includes(bot)) ?? bots.at(0);
    return bots.find((bot) => bot === this.last?.bot) ?? best ?? '';
  });
  /** Whether a bot flies along the edge of a prop. */
  protected readonly isFollowed = signal(this.last?.isFollowed ?? false);
  /** Whether it does that now. */
  private readonly follows = computed(
    () => this.kind() === 'prop' && !this.isSearched() && this.isFollowed() && !!this.bot(),
  );
  /** The speed of the bot. */
  protected readonly speed = signal(this.last?.speed ?? 800);
  /** Whether the end of a line leads straight back to its start. */
  protected readonly isRound = signal(this.last?.isRound ?? false);
  /** Whether the player sees the path. */
  protected readonly isDrawn = signal(this.last?.isDrawn ?? false);
  /** The colour of the path. */
  protected readonly ink = signal(this.last?.ink ?? '#ffffff');
  /** Where the shape stands: as before, at the wall, or where the upper picture looked when the dialog was opened. */
  private readonly aim = this.isBrought
    ? this.seen()
    : (this.last?.aim ?? this.side?.aim ?? this.seen());
  /** Whether the shape has exactly the size of the wall. */
  protected readonly isStretched = signal(this.last?.isStretched ?? false);
  /** How wide the frame is in the map. */
  protected readonly width = linkedSignal(
    () => this.wall?.[0] ?? this.last?.width ?? this.firstWidth(),
  );
  /** The distance between two spawn points. At first, letters of a short word are easy to read. */
  protected readonly gap = signal(this.last?.gap ?? this.firstGap());
  /** Whether the old spawn points go away. */
  protected readonly isOnly = signal(this.last?.isOnly ?? true);

  /** The whole picture, without its background if that is no part of the shape. */
  protected readonly whole = computed(() => {
    const raster = this.drawing()?.raster;
    return raster && this.isCutOut() && !this.isPhoto() ? cutOut(raster) : raster;
  });
  /** The corners of the whole picture in cells. */
  private readonly edges = computed((): [Spot, Spot] => {
    const { width, height } = this.drawing()?.raster ?? { width: 1, height: 1 };
    return [
      [0, 0],
      [width, height],
    ];
  });
  /** The corners of what counts in it. */
  private readonly content = computed((): [Spot, Spot] => {
    const raster = this.whole();
    return raster && !this.isPhoto() ? boundsOf(silhouette(raster)) : this.edges();
  });
  /** The picture and its frame. */
  protected readonly stand = computed((): Stand => {
    const [low, high] = this.content();
    const own = Math.max(high[0] - low[0], 1) / Math.max(high[1] - low[1], 1);
    const wall = this.isStretched() ? null : this.wall;
    const ratio = wall ? wall[0] / wall[1] : (this.ratio() ?? own);
    return { picture: this.edges()[1], box: [low, high], ratio };
  });
  /** Whether the shape is the line of an SVG, which nothing can cut. */
  private readonly isLine = computed(() => this.kind() === 'path' && !!this.drawing()?.line);
  /** Whether the picture can be moved in a frame. */
  protected readonly isLoose = computed(
    () => !!this.drawing() && !this.isStretched() && !this.isLine(),
  );
  /** Which part of the picture is in the frame, or nothing if the frame is just around what counts. */
  private readonly cropped = computed((): View | null => {
    if (!this.isLoose()) return null;
    const isOwn = this.wall || this.ratio() !== null;
    return this.view() ?? (isOwn ? this.firstView() : null);
  });
  /** The same, also if nobody has chosen a part. */
  protected readonly viewed = computed(() => this.cropped() ?? filled(this.stand()));
  /** Whether the picture is larger than the frame. */
  private readonly isNear = computed(() => {
    const view = this.cropped();
    return !!view && zoomOf(view, this.stand()) > 1;
  });
  /** The corners of the part of the picture from which the shape is made. */
  private readonly shown = computed((): [Spot, Spot] => {
    const view = this.cropped();
    return view ? shownOf(view, this.stand()) : this.edges();
  });
  /** The cells of this part. */
  private readonly raster = computed((): Raster | null => {
    const [drawing, bare, corners] = [this.drawing(), this.whole(), this.shown()];
    if (!drawing || !bare) return null;
    if (!this.cropped()) return bare;
    const part = drawing.part(corners);
    return bare === drawing.raster
      ? part
      : cutOutPart(part, { whole: drawing.raster, bare, corners });
  });
  /** The cells, sorted into colours. */
  protected readonly grid = computed(() => {
    const raster = this.raster();
    const most = this.kind() === 'prop' && !this.isLabels() ? this.most() : 1;
    return raster ? sortColours(raster, most, false) : null;
  });
  /** The borders of all colours. */
  private readonly tracing = computed(() => {
    const grid = this.grid();
    return grid && new Tracing(grid, this.kind() === 'prop' && !this.isFlat());
  });
  /** The areas of all colours of the picture. */
  protected readonly parts = computed(() => {
    const tracing = this.tracing();
    return tracing ? tracing.parts(tracing.within(this.vertices())) : [];
  });
  /** The same areas with the colours that somebody wants. */
  protected readonly painted = computed(() =>
    this.parts().map((part) => ({ ...part, colour: this.paints()[part.colour] ?? part.colour })),
  );
  /** Whether the shape is a line that ends somewhere else than it begins. */
  protected readonly isOpen = computed(() => {
    const drawing = this.drawing();
    return !!drawing?.line && !drawing.isClosed && !this.cropped();
  });
  /** Returns the closed line along which the bot goes, if it may be so many cells off. */
  private readonly way = computed((): ((tolerance: number) => Spot[]) => {
    const [tracing, drawing] = [this.tracing(), this.drawing()];
    if (!tracing || !drawing) return () => [];
    const { line, isClosed } = drawing;
    const trace = this.isText() ? tour : outline;
    if (!line || this.cropped()) return (tolerance) => trace(tracing, tolerance);
    const thinned = thinner(isClosed ? [...line, line[0]] : line);
    const isRound = this.isRound();
    return (tolerance) =>
      isClosed ? thinned(tolerance).slice(0, -1) : roundTrip(thinned(tolerance), isRound);
  });
  /** The closed line along which the bot goes. */
  private readonly line = computed((): Spot[] => {
    const grid = this.grid();
    return grid ? closest(this.turns(), grid, this.way()) : [];
  });
  /** The corners of the box around the shape. */
  private readonly inner = computed((): [Spot, Spot] => {
    const raster = this.raster();
    if (raster && this.isPhoto()) {
      return [
        [0, 0],
        [raster.width, raster.height],
      ];
    }
    const grid = this.grid();
    if (this.kind() === 'path') return boxOf(this.line());
    return grid ? boundsOf(grid) : boxOf([]);
  });
  /** The corners of the frame, in the cells of the part that is in it. */
  private readonly bounds = computed((): [Spot, Spot] => {
    const [view, raster, [from, to]] = [this.cropped(), this.raster(), this.shown()];
    if (!view || !raster) return this.inner();
    const by = [raster.width / (to[0] - from[0]), raster.height / (to[1] - from[1])];
    return cornersOf(view, this.stand()).map((corner) =>
      corner.map((value, axis) => (value - from[axis]) * by[axis]),
    ) as [Spot, Spot];
  });
  /** Centimetres of a cell. */
  private readonly size = computed(() => {
    const [low, high] = this.bounds();
    return this.width() / Math.max(high[0] - low[0], 1);
  });
  /** How many times as high as wide a cell is. */
  private readonly tall = computed(() => {
    const [low, high] = this.bounds();
    const isStretched = this.wall && this.isStretched();
    if (!this.cropped() && !isStretched) return 1;
    const height = isStretched ? this.wall[1] : this.width() / this.stand().ratio;
    return height / Math.max(high[1] - low[1], 1) / this.size();
  });
  /** How high the frame is in the map. */
  protected readonly height = computed(() => {
    const [low, high] = this.bounds();
    return (high[1] - low[1]) * this.size() * this.tall();
  });
  /** Where the part of the picture is, in percent of the frame. */
  protected readonly place = computed(() => {
    const [[low, high], raster] = [this.bounds(), this.raster()];
    const all = [0, 1].map((axis) => 100 / Math.max(high[axis] - low[axis], 1));
    return {
      left: -low[0] * all[0],
      top: -low[1] * all[1],
      width: (raster?.width ?? 0) * all[0],
      height: (raster?.height ?? 0) * all[1],
    };
  });
  /** Where the spawn points are in the picture. */
  protected readonly spots = computed(() => {
    const grid = this.grid();
    return grid && this.kind() === 'spawns' ? spread(grid, this.gap() / this.size()) : [];
  });
  /** How far a bot must stay away from everything. */
  private readonly reach = computed(() => reachOf(this.scene()));
  /** How much the shape needs in front of a wall or above the ground. */
  private readonly space = computed(() => {
    if (this.kind() !== 'prop') return this.reach();
    if (this.aim?.isTop) return this.follows() ? this.reach() : 0;
    return this.wall ? 0 : ROOM + this.depth();
  });
  /** Where the shape stands in the map. */
  private readonly frame = computed((): Frame | null => {
    if (!this.aim) return null;
    const [low, high] = this.bounds();
    const [size, tall] = [this.size(), this.tall()];
    const centre: Spot = [(low[0] + high[0]) / 2, (low[1] + high[1]) / 2];
    const below = Math.min(this.inner()[1][1], high[1]) - centre[1];
    return {
      middle: middleOf(this.aim, 2 * below * size * tall, this.space()),
      yaw: this.aim.yaw,
      size,
      tall,
      centre,
    };
  });
  /** The mesh, as it is before somebody moves it. */
  private readonly coats = computed(() => {
    const frame = this.frame();
    if (!frame || this.kind() === 'spawns' || this.isLabels()) return [];
    if (this.isPhoto()) {
      const [photo, raster] = [this.photos.photo(), this.raster()];
      return photo && raster ? photoCoats(photo, frame, raster.width / photo.width) : [];
    }
    if (this.kind() === 'prop') return coatsOf(this.painted(), frame, this.depth());
    const isThere = this.isDrawn() && this.line().length > 2;
    return isThere ? [strip(this.line(), frame, this.ink().slice(1), LINE_WIDTH)] : [];
  });
  /** The text labels, and how many cells of the picture are as long as one of theirs. */
  private readonly signs = computed(() => {
    const [mosaic, raster] = [this.photos.mosaic(), this.raster()];
    if (!this.isLabels() || !mosaic || !raster) return null;
    return { all: mosaic.labels, by: raster.width / mosaic.width };
  });
  /** Count of the text labels. */
  protected readonly tally = computed(() => this.signs()?.all.length ?? 0);
  /** The box around the shape, as it is before somebody moves it. */
  private readonly around = computed(() => {
    const [signs, frame] = [this.signs(), this.frame()];
    return signs && frame ? boxOfLabels(signs.all, frame, signs.by) : boxAround(this.coats());
  });
  /** Count of the vertices of the mesh. */
  protected readonly corners = computed(() =>
    this.coats().reduce((sum, coat) => sum + coat.corners.length, 0),
  );
  /** The size of the shape in the file, in megabytes. */
  protected readonly weight = computed(() => {
    const texts = this.signs()?.all.reduce((sum, { text }) => sum + text.length, 0) ?? 0;
    const bytes = this.corners() * BYTES_EACH + this.tally() * BYTES_OF_LABEL + texts;
    return bytes / 1e6;
  });
  /** What happens with the photo. */
  protected readonly status = computed(() => {
    const gain = this.photos.gain();
    const closer = `${gain} % closer to the picture than at first.`;
    const all: Record<Step, string> = {
      first: this.photos.look()
        ? 'Trying other ways to make it. You can already add this one.'
        : 'Making the first version …',
      enhance: gain ? `Getting better: ${closer}` : 'Looking for a better version …',
      ending: 'Finishing the last versions …',
      nothing: gain ? closer : 'You can add it now, or let it get closer to the picture first.',
    };
    return all[this.photos.step()];
  });
  /** Where the slider for the level of detail is, in percent. */
  protected readonly level = computed(() => {
    const [low, high] = RANGES[this.amount()];
    const share = Math.log(this.wanted() / low) / Math.log(high / low);
    return Math.min(100, Math.max(0, share * 100));
  });
  /** Count of the vertices that all details would take, if that is more than somebody wants. */
  protected readonly complete = computed(() => {
    if (this.isSearched()) return 0;
    const count = this.tracing()?.count(FINEST) ?? 0;
    return count > this.vertices() ? count : 0;
  });
  /** How often the bot turns, and the seconds of a round. */
  protected readonly round = computed(() => {
    const line = this.line();
    return { turns: line.length, time: (lengthOf(line) * this.size()) / this.speed() };
  });
  /** What the picture of the result shows. */
  protected readonly preview = computed(() => {
    const [low, high] = this.bounds();
    const [width, height] = [Math.max(high[0] - low[0], 1), Math.max(high[1] - low[1], 1)];
    const edge = MARGIN * Math.max(width, height);
    const tall = this.tall();
    const view = [low[0], low[1] * tall, width, height * tall];
    const isPath = this.kind() === 'path';
    const hasLine = isPath || this.follows();
    return {
      view: view.join(' '),
      ratio: width / (height * tall),
      stretch: `scale(1 ${tall})`,
      parts: isPath ? [] : this.layers(),
      line: hasLine && this.line().length ? `${written(this.line())}Z` : '',
      start: hasLine ? this.line().at(0) : undefined,
      dot: Math.max(edge / 4, 2),
      radius: Math.min(this.gap() / this.size() / 3, edge),
    };
  });
  /** The path of the bot, if it has one. */
  private readonly path = computed((): Change[] => {
    const [frame, line] = [this.frame(), this.line()];
    if (!frame || line.length < 3 || !this.bot()) return [];
    const depth = this.kind() === 'prop' ? -this.reach() : 0;
    const points = line.map((spot) => this.moved(placeAt(frame, spot, depth)));
    return [{ do: 'path', bot: this.bot(), points, speed: this.speed() }];
  });
  /** The change that adds the mesh, if there is any. */
  private readonly mesh = computed((): Change[] => {
    const coats = this.coats().map((coat) => ({ ...coat, corners: coat.corners.map(rounded) }));
    const box = boxAround(this.coats());
    if (!box) return [];
    const old = this.old();
    if (!old) return [{ do: 'shape', coats }];
    const [middle, size, turn] = inPlaceOf(old.item, old.box, box);
    return [{ do: 'shape', coats, place: [rounded(middle), rounded(size), turn] }];
  });
  /** The change that adds the text labels, if there are any. */
  private readonly writing = computed((): Change[] => {
    const [signs, frame] = [this.signs(), this.frame()];
    if (!signs?.all.length || !frame) return [];
    return [
      {
        do: 'labels',
        writing: placed(signs.all, frame, signs.by, (place) => this.carry(place)),
      },
    ];
  });
  /** The shape from before, and the box that it would have if nobody had moved it. */
  private readonly old = computed((): { item: Item; box: Box } | null => {
    const { body, source } = this.root ?? {};
    if (!body || !source?.box) return null;
    if (!this.isBrought) return plain(body, source.box);
    const box = boxAround(this.coats());
    return box && { item: upright(body, source.box, box, !!this.aim?.isTop), box };
  });
  /** What becomes of the shape in the copy, or nothing if something is missing. */
  protected readonly result = computed((): Change[] => {
    const frame = this.frame();
    if (!frame) return [];
    if (this.isLabels()) return this.writing();
    if (this.kind() === 'prop') {
      const mesh = this.mesh();
      return mesh.length && this.follows() ? [...mesh, ...this.path()] : mesh;
    }
    if (this.kind() === 'path') return this.path().length ? [...this.mesh(), ...this.path()] : [];
    const places = this.spots().map((spot) => this.moved(placeAt(frame, spot)));
    return places.length ? [{ do: 'spawns', places, is_only: this.isOnly() }] : [];
  });

  /** What helps if nothing is left of the shape. */
  protected readonly advice = computed(() => {
    if (this.kind() === 'prop' && !this.room()) {
      return 'No surface of this map is free for a colour.';
    }
    return this.kind() === 'spawns'
      ? 'Try it with a smaller distance.'
      : 'Try it with the background or with larger numbers.';
  });

  /** Opens the dialog above everything else, and draws the picture of last time. */
  constructor() {
    const picture = this.last?.picture;
    const isDrawn = (picture ? this.load(drawAgain(picture)) : Promise.resolve(true)).then(() =>
      this.count(),
    );
    afterNextRender(() => {
      if (this.isBrought) void isDrawn.then(() => this.bring());
      else this.box().nativeElement.showModal();
    });
    effect(() => this.look());
    effect(() => this.paintPhoto());
  }

  /** Has the triangles or the text labels of a photo found, if the shape is one. */
  private look(): void {
    const [drawing, light] = [this.drawing(), this.light()];
    if (this.isLabels() && drawing) {
      this.lookForLabels(drawing);
      return;
    }
    if (!this.isPhoto() || !drawing || !light) {
      untracked(() => this.photos.stop());
      return;
    }
    const [vertices, tints] = [this.fineness(), Math.min(this.most(), MOST_TINTS)];
    const cells = Math.min(MOST_CELLS, Math.max(FEWEST_CELLS, vertices * CELLS_EACH));
    const shown = this.shown();
    untracked(() =>
      this.photos.open(`${vertices} ${tints} ${shown.join()} ${this.compact()}`, () => ({
        raster: drawing.part(shown, cells),
        light,
        tints,
        vertices,
      })),
    );
  }

  /** Has the text labels of a picture found. */
  private lookForLabels(drawing: Drawing): void {
    const [labels, isCutOut, grid] = [this.labels(), this.isCutOut(), this.grid()];
    const cells = labels > MANY_LABELS ? MANY_SIGNS : FEW_SIGNS;
    const shown = this.shown();
    untracked(() =>
      this.photos.open(`labels ${labels} ${isCutOut} ${shown.join()} ${this.compact()}`, () => {
        const raster = drawing.part(shown, cells);
        return { raster: grid ? without(raster, grid) : raster, labels };
      }),
    );
  }

  /** Shows the best photo so far. */
  private paintPhoto(): void {
    const [canvas, look] = [this.canvas()?.nativeElement, this.photos.look()];
    if (!canvas) return;
    canvas.width = look?.width ?? 1;
    canvas.height = look?.height ?? 1;
    if (look) {
      canvas
        .getContext('2d')
        ?.putImageData(new ImageData(look.pixels, look.width, look.height), 0, 0);
    }
  }

  /** Puts the shape where the upper picture looks. */
  private bring(): void {
    if (this.result().length) {
      this.add();
    } else {
      this.notice.complain(this.problem() || 'There is nothing in front of you to put it at.');
    }
    this.leave();
  }

  /** Returns where the upper picture looks. A shape that had the size of a wall is a bit in front of the new one. */
  private seen(): Aim | null {
    const aim = this.builder.aim(this.eyes(), this.session.showsClips(), this.root?.body);
    if (!aim || aim.isTop || !this.last?.wall) return aim;
    return { ...aim, place: middleOf(aim, 0, ROOM) };
  }

  /** Returns the eyes of the player. */
  private eyes(): Vec3 {
    return this.scene()?.eyes ?? [0, 0, 0];
  }

  /** Counts the colours that nothing else needs once the old shape is gone. */
  private freed(): number {
    const { body } = this.root ?? {};
    const others = this.builder.shapes().filter(({ item }) => item.id !== body?.id);
    const used = new Set(others.flatMap(({ item }) => item.mesh?.colours ?? []));
    return [...new Set(body?.mesh?.colours)].filter((colour) => !used.has(colour)).length;
  }

  /** Returns something that lasts until there is another picture, or longer if a function says so. */
  private keptFor<T>(first: T | null, isKept: () => boolean): WritableSignal<T | null> {
    return linkedSignal<Drawing | string | null, T | null>({
      source: () => this.subject(),
      computation: (now, before) => {
        if (!before) return first;
        const isSame = !now || !before.source || untracked(isKept);
        return isSame ? before.value : null;
      },
    });
  }

  /**
   * Returns what is in a frame at first: all of it if there are holes, and otherwise as much as fills the frame. A shape
   * from before there were frames is as large as it was.
   */
  private firstView(): View {
    const stand = this.stand();
    const { last, wall } = this;
    if (last && wall && !last.view && !last.isStretched && !this.isNew()) {
      return spanning(stand, wall[0] / last.width);
    }
    const raster = this.whole();
    return raster && (this.isPhoto() || isFull(raster)) ? filled(stand) : whole(stand);
  }

  /** Puts another part of the picture into the frame, which keeps its shape from now on. */
  protected show(view: View): void {
    if (!this.wall) this.ratio.set(this.stand().ratio);
    this.view.set(view);
  }

  /** Changes the width or the height of the frame, or shows the old one again if the new one makes no sense. */
  protected resize(axis: 0 | 1, field: HTMLInputElement): void {
    const size = [this.width(), this.height()];
    const wanted = field.valueAsNumber;
    if (wanted >= Number(field.min)) {
      const by = wanted / size[axis];
      if (this.isFree()) this.reshape(size.map((it, i) => (i === axis ? wanted : it)) as Spot);
      else this.width.set(size[0] * by);
    }
    field.value = String(this.written([this.width(), this.height()][axis]));
  }

  /** Gives the frame another shape. The picture stays as it is in it. */
  private reshape([width, height]: Spot): void {
    const [before, view] = [this.stand(), this.view()];
    this.ratio.set(width / height);
    this.width.set(width);
    if (view) this.view.set(refitted(view, before, this.stand()));
  }

  /** Returns a length without more digits than somebody needs. */
  protected written(value: number): number {
    return Math.round(value * 10) / 10;
  }

  /** Returns a width that fills a good part of what the player sees. */
  private firstWidth(): number {
    const far = this.aim ? length(minus(this.aim.place, this.eyes())) : 0;
    return Math.max(1, Math.round((far * SHARE) / STEP)) * STEP;
  }

  /** Returns a distance that leaves some spawn points beside each other in a letter. */
  private firstGap(): number {
    return Math.max(1, Math.round(this.width() / ROW / GAP_STEP)) * GAP_STEP;
  }

  /** Returns exactly where a place of the shape is, if somebody has moved the old one. */
  private carry(place: Vec3): Vec3 {
    const old = this.old();
    return old ? carried(old.item, old.box, place) : place;
  }

  /** Returns where a place of the shape is, without more digits than it needs. */
  private moved(place: Vec3): Vec3 {
    return rounded(this.carry(place));
  }

  /** Draws the triangles of all colours, those of the layer at the back first. */
  private layers(): { colour: string; path: string }[] {
    const all = this.painted().flatMap(({ colour, areas, levels }) =>
      areas.map((area, i) => ({ colour, area, level: levels[i] })),
    );
    const groups = Map.groupBy(all, ({ colour, level }) => `${level} ${colour}`);
    const sorted = [...groups.values()].toSorted((a, b) => a[0].level - b[0].level);
    return sorted.map((group) => ({
      colour: `#${group[0].colour}`,
      path: group.map(({ area }) => triangles(area)).join(''),
    }));
  }

  /** Sets the numbers of a shape from before there were any. */
  private count(): void {
    const detail = this.last?.detail ?? null;
    if (detail === null) return;
    const [grid, tracing] = [this.grid(), this.tracing()];
    if (!grid || !tracing) return;
    const tolerance = toleranceOf(detail, grid);
    this.vertices.set(Math.max(tracing.count(tolerance), FEWEST));
    this.turns.set(Math.max(this.way()(tolerance).length, FEWEST));
  }

  /** Reads a file. */
  protected async open(files: FileList | null | undefined): Promise<void> {
    const file = files?.[0];
    if (!file) return;
    this.isText.set(false);
    if (!(await this.load(drawFile(file)))) return;
    this.isNew.set(true);
    this.name.set(file.name);
  }

  /** Shows a picture as soon as it is drawn. */
  private async load(drawing: Promise<Drawing>): Promise<boolean> {
    this.problem.set('');
    try {
      this.drawn.set(await drawing);
      return true;
    } catch (error) {
      this.problem.set(error instanceof Error ? error.message : String(error));
      return false;
    }
  }

  /** Gives a colour of the picture, or the text, another one. */
  protected paint(own: string, wanted: string): void {
    if (this.isText()) this.colour.set(wanted);
    else this.paints.update((paints) => ({ ...paints, [own]: wanted.slice(1) }));
  }

  /** Takes a file that somebody drops. */
  protected drop(event: DragEvent): void {
    event.preventDefault();
    void this.open(event.dataTransfer?.files);
  }

  /** Changes a length, or shows the old one again if the new one makes no sense. */
  protected change(
    what: 'thickness' | 'speed' | 'gap' | 'most' | 'vertices' | 'fineness' | 'labels' | 'turns',
    input: HTMLInputElement,
  ): void {
    const [low, high] = [Number(input.min), Number(input.max || Infinity)];
    const value = input.valueAsNumber;
    if (value >= low && value <= high) this[what].set(value);
    input.value = String(this[what]());
  }

  /** Sets the level of detail with the slider. */
  protected slide(share: number): void {
    const [low, high] = RANGES[this.amount()];
    this[this.amount()].set(Number((low * (high / low) ** (share / 100)).toPrecision(2)));
  }

  /** Returns all settings. */
  private settings(): Source {
    return {
      kind: this.kind(),
      isText: this.isText(),
      text: this.text(),
      font: this.font(),
      colour: this.colour(),
      name: this.name(),
      picture: this.picture(),
      paints: this.paints(),
      most: this.most(),
      isCutOut: this.isCutOut(),
      vertices: this.vertices(),
      made: this.made(),
      fineness: this.fineness(),
      labels: this.labels(),
      turns: this.turns(),
      detail: null,
      isFlat: this.isFlat(),
      thickness: this.thickness(),
      width: this.width(),
      ratio: this.wall ? null : this.ratio(),
      view: this.cropped(),
      isStretched: this.isStretched(),
      isFollowed: this.isFollowed(),
      bot: this.bot(),
      speed: this.speed(),
      isRound: this.isRound(),
      isDrawn: this.isDrawn(),
      ink: this.ink(),
      gap: this.gap(),
      isOnly: this.isOnly(),
      aim: this.aim ?? { place: [0, 0, 0], yaw: 0, isTop: false },
      wall: this.wall,
      box: this.around(),
    };
  }

  /** Puts the shape into the map, in place of the old one or of a wall. */
  protected add(): void {
    const source = this.settings();
    const note = noteOf(source, () => this.simple());
    const made = this.result().map((it) =>
      it.do === 'shape' || it.do === 'labels' ? { ...it, note } : it,
    );
    const hidden: Change[] = this.block ? [{ do: 'hide', item: this.block.id }] : [];
    this.builder.put([...(this.root?.gone ?? []), ...hidden, ...made], source);
    this.close();
  }

  /** Returns what the shape can be drawn from again. */
  private picture(): string {
    if (this.isSearched()) return this.compact();
    return this.isText() ? '' : (this.drawing()?.picture ?? '');
  }

  /** Returns the settings with a picture that needs little space in a file. It only has what is in the frame. */
  private simple(): Partial<Source> {
    if (this.isSearched()) return { picture: this.compact() };
    const [grid, view] = [this.grid(), this.cropped()];
    const picture = grid ? pictureOf(grid) : '';
    if (!view) return { picture };
    return { picture, view: within(view, this.stand(), this.shown()), isCutOut: false };
  }

  /** Closes the dialog. */
  protected close(): void {
    this.box().nativeElement.close();
  }

  /** Forgets the dialog after it was closed. */
  protected leave(): void {
    this.photos.stop();
    this.panes.shape.set(null);
  }
}
