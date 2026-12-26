// Reads pictures, SVG files and text with the browser (docs/builder.md).

import type { Grid, Raster, Spot } from './shape';

/** What somebody imports. */
export interface Drawing {
  /** Its cells. */
  raster: Raster;
  /** The longest line in cells, if it is an SVG that only has lines. */
  line: Spot[] | null;
  /** Whether that line ends where it began. */
  isClosed: boolean;
  /** What it can be drawn from again: the address of a picture, or the text of an SVG. */
  picture: string;
  /**
   * Returns the cells between two corners of `raster`: about so many, but not more than the file has, or as many as
   * `raster` has on its longer side.
   */
  part(corners: [Spot, Spot], cells?: number): Raster;
}

/** A line of an SVG file. */
type Way = Pick<Drawing, 'line' | 'isClosed'>;

const CELLS = 1024;
const SIZES = [512, CELLS];
const PIXEL_ART = 48;
const SMALL = 1024;
const QUALITY = 0.8;
const LETTER = 100;
const ROW = 1.2;
const CLOSE = 6;
const LINES = 'path, line, polyline, polygon, circle, ellipse, rect';
const OTHERS = 'text, image, use, foreignObject';
const APART = 'defs, clipPath, mask, symbol, marker, pattern';
const NO_LINE: Way = { line: null, isClosed: true };

/** Makes an empty picture. */
function blank(width: number, height: number): CanvasRenderingContext2D {
  const canvas = document.createElement('canvas');
  canvas.width = Math.max(1, Math.round(width));
  canvas.height = Math.max(1, Math.round(height));
  const context = canvas.getContext('2d', { willReadFrequently: true });
  if (!context) throw new Error('this browser cannot read pictures');
  return context;
}

/** Returns the cells of a picture. */
function cellsOf(context: CanvasRenderingContext2D): Raster {
  const { width, height } = context.canvas;
  return { width, height, pixels: context.getImageData(0, 0, width, height).data };
}

/** Loads a picture from its address. */
async function load(address: string): Promise<HTMLImageElement> {
  const image = new Image();
  image.src = address;
  try {
    await image.decode();
  } catch {
    throw new Error('the browser cannot read this file as a picture');
  }
  return image;
}

/** Returns the content of a file as an address, because the page may load nothing else. */
const addressOf = (file: Blob): Promise<string> =>
  new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.addEventListener('load', () => resolve(reader.result as string));
    reader.addEventListener('error', () => reject(new Error('the file cannot be read')));
    reader.readAsDataURL(file);
  });

/** Returns how many times as many cells a part of a picture gets. One that is no whole picture gets as many as those. */
function growth([width, height]: Spot, isWhole: boolean, cells?: number): number {
  const least = CELLS / Math.max(width, height);
  if (!cells) return least;
  return Math.min(Math.sqrt(cells / (width * height)), isWhole ? 1 : Math.max(1, least));
}

/** Draws a part of a picture that begins at a corner. All lengths are pixels of the file. */
function partOf(image: HTMLImageElement, [x, y]: Spot, size: Spot, cells?: number): Raster {
  const { naturalWidth: width, naturalHeight: height } = image;
  const by = growth(size, size[0] >= width && size[1] >= height, cells);
  const context = blank(size[0] * by, size[1] * by);
  context.imageSmoothingEnabled = Math.max(width, height) > PIXEL_ART;
  context.imageSmoothingQuality = 'high';
  context.drawImage(image, x, y, ...size, 0, 0, context.canvas.width, context.canvas.height);
  return cellsOf(context);
}

/** Draws a picture into cells. One that was in cells before keeps them. */
async function drawPicture(address: string): Promise<Pick<Drawing, 'raster' | 'picture' | 'part'>> {
  const image = await load(address);
  const longest = Math.max(image.naturalWidth, image.naturalHeight, 1);
  const isPixelArt = longest <= PIXEL_ART;
  const isDone = SIZES.some((size) => longest <= size && longest > size - PIXEL_ART);
  const by = isPixelArt ? Math.floor(CELLS / longest) : isDone ? 1 : CELLS / longest;
  const context = blank(image.naturalWidth * by, image.naturalHeight * by);
  context.imageSmoothingEnabled = !isPixelArt;
  context.imageSmoothingQuality = 'high';
  context.drawImage(image, 0, 0, context.canvas.width, context.canvas.height);
  const raster = cellsOf(context);
  const across = [image.naturalWidth / raster.width, image.naturalHeight / raster.height];
  return {
    raster,
    picture: context.canvas.toDataURL(),
    part: ([low, high], cells) => {
      const size: Spot = [(high[0] - low[0]) * across[0], (high[1] - low[1]) * across[1]];
      return partOf(image, [low[0] * across[0], low[1] * across[1]], size, cells);
    },
  };
}

/** Tells whether an SVG paints the inside of a line. */
function isFilled(line: Element): boolean {
  if (line.localName === 'line') return false;
  for (let it: Element | null = line; it; it = it.parentElement) {
    const fill = (it as SVGElement).style?.fill || it.getAttribute('fill');
    if (fill) return fill !== 'none';
  }
  return true;
}

/** Returns everything that moves the points of an element of an SVG. */
function movesOf(element: Element): DOMMatrix {
  let moves = new DOMMatrix();
  for (let it: Element | null = element; it; it = it.parentElement) {
    const own = it instanceof SVGGraphicsElement && it.transform.baseVal.consolidate();
    if (own) moves = DOMMatrix.fromMatrix(own.matrix).multiply(moves);
  }
  return moves;
}

/** Returns how long a line is that ends somewhere else than it begins. */
const long = (way: Spot[]): number =>
  way.slice(1).reduce((sum, [x, y], i) => sum + Math.hypot(x - way[i][0], y - way[i][1]), 0);

/** Returns the longest line of an SVG that only has lines, in cells. */
function longestLine(root: SVGSVGElement, [left, top]: Spot, by: number): Way {
  const lines = [...root.querySelectorAll<SVGGeometryElement>(LINES)];
  const shown = lines.filter((line) => !line.closest(APART));
  if (!shown.length || root.querySelector(OTHERS) || shown.some(isFilled)) return NO_LINE;
  const ways = shown.map((line): Spot[] => {
    const moves = movesOf(line);
    const total = line.getTotalLength();
    const count = Math.max(2, Math.min(2 * CELLS, Math.ceil(total * by)));
    return Array.from({ length: count + 1 }, (_, i) => {
      const { x, y } = moves.transformPoint(line.getPointAtLength((total * i) / count));
      return [(x - left) * by, (y - top) * by];
    });
  });
  const [line] = ways.toSorted((a, b) => long(b) - long(a));
  const [first, last] = [line[0], line.at(-1) ?? line[0]];
  const isClosed = Math.hypot(last[0] - first[0], last[1] - first[1]) < CLOSE;
  return { line: isClosed ? line.slice(0, -1) : line, isClosed };
}

/** Draws an SVG in its best size. Nothing in it runs or loads anything. */
async function drawVectors(text: string): Promise<Drawing> {
  const page = new DOMParser().parseFromString(text, 'image/svg+xml');
  const root = page.documentElement;
  if (!(root instanceof SVGSVGElement)) throw new Error('this SVG file is damaged');
  const own = (root.getAttribute('viewBox') ?? '').split(/[\s,]+/).map(Number);
  const sizes = ['width', 'height'].map((name) => parseFloat(root.getAttribute(name) ?? ''));
  const hasBox = own.length === 4 && own.every(Number.isFinite) && own[2] > 0 && own[3] > 0;
  const [left, top, width, height] = hasBox ? own : [0, 0, sizes[0] || 300, sizes[1] || 150];
  const by = CELLS / Math.max(width, height);
  root.setAttribute('viewBox', [left, top, width, height].join(' '));
  root.setAttribute('width', String(Math.max(1, Math.round(width * by))));
  root.setAttribute('height', String(Math.max(1, Math.round(height * by))));
  const written = new XMLSerializer().serializeToString(root);
  const drawn = await drawPicture(
    `data:image/svg+xml;charset=utf-8,${encodeURIComponent(written)}`,
  );
  return { ...drawn, picture: text, ...longestLine(root, [left, top], by) };
}

/** Reads a picture or an SVG file. */
export async function drawFile(file: File): Promise<Drawing> {
  const isVector = file.type === 'image/svg+xml' || file.name.toLowerCase().endsWith('.svg');
  if (isVector) return drawVectors(await file.text());
  return drawAgain(await addressOf(file));
}

/** Draws a picture from its address or an SVG from its text. */
export async function drawAgain(picture: string): Promise<Drawing> {
  if (!picture.startsWith('data:')) return drawVectors(picture);
  return { ...(await drawPicture(picture)), ...NO_LINE };
}

/** Returns the address of a picture that only has the colours of a grid. */
export function pictureOf({ width, height, cells, colours }: Grid): string {
  const context = blank(width, height);
  const image = context.createImageData(context.canvas.width, context.canvas.height);
  const paints = colours.map((colour) => parseInt(colour, 16));
  cells.forEach((there, cell) => {
    const paint = paints[there - 1] ?? 0;
    const parts = [paint >> 16, (paint >> 8) & 255, paint & 255, there ? 255 : 0];
    image.data.set(parts, cell * 4);
  });
  context.putImageData(image, 0, 0);
  return context.canvas.toDataURL();
}

/** Returns the address of a small copy of a picture. One of which only a part is seen can be twice as large. */
export function smallOf({ width, height, pixels }: Raster, isNear: boolean): string {
  const whole = blank(width, height);
  whole.putImageData(new ImageData(new Uint8ClampedArray(pixels), width, height), 0, 0);
  const by = Math.min(1, (SMALL * (isNear ? 2 : 1)) / Math.max(width, height));
  const context = blank(width * by, height * by);
  context.imageSmoothingQuality = 'high';
  context.drawImage(whole.canvas, 0, 0, context.canvas.width, context.canvas.height);
  return context.canvas.toDataURL('image/webp', QUALITY);
}

/** Draws lines of text with a font and a colour. */
export function drawText(text: string, font: string, colour: string): Drawing {
  const rows = text.split('\n');
  const style = `700 ${LETTER}px ${font}`;
  const ruler = blank(1, 1);
  ruler.font = style;
  const width = Math.max(1, ...rows.map((row) => ruler.measureText(row).width)) + LETTER / 5;
  const height = rows.length * LETTER * ROW + LETTER / 5;
  const by = CELLS / Math.max(width, height);
  const part = ([low, high]: [Spot, Spot]): Raster => {
    const near = CELLS / Math.max(high[0] - low[0], high[1] - low[1]);
    const context = blank((high[0] - low[0]) * near, (high[1] - low[1]) * near);
    context.scale(near, near);
    context.translate(-low[0], -low[1]);
    context.scale(by, by);
    context.font = style;
    context.fillStyle = colour;
    context.textAlign = 'center';
    context.textBaseline = 'middle';
    rows.forEach((row, i) => {
      context.fillText(row, width / 2, LETTER / 10 + (i + 0.5) * LETTER * ROW);
    });
    return cellsOf(context);
  };
  const raster = part([
    [0, 0],
    [width * by, height * by],
  ]);
  return { raster, picture: '', part, ...NO_LINE };
}
