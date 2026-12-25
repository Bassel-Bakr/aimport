// What a worker does for a photo (docs/builder.md, "Photos").

import type { Light } from '../data';
import type { Raster } from '../shape';
import { Dice } from './dice';
import { Dotter, type Dotting } from './dots';
import { type Picture, type Rgb, Shades, pictureFrom } from './light';
import { Painter, type Part, type Version } from './painter';
import { type Look, type Photo, draw, judged, lookAt, photoOf } from './photo';
import { Signer, type Version as Labels, type Written } from './signs';
import { Palettes } from './tints';

/** Something that a worker can do. */
export type Task =
  | { do: 'open'; raster: Raster; light: Light | null }
  | { do: 'tints'; count: number; grain: number; time: number; seed: number }
  | { do: 'first'; tints: Rgb[]; most: number }
  | { do: 'polish'; tints: Rgb[]; most: number; one: Version; time: number; seed: number }
  | {
      do: 'cross';
      tints: Rgb[];
      most: number;
      one: Version;
      other: Version;
      time: number;
      seed: number;
    }
  | { do: 'parts'; tints: Rgb[]; most: number; one: Version }
  | { do: 'finish'; tints: Rgb[]; parts: Part[]; vertices: number; ways: Dotting[] }
  | LabelTask;

/** Something that a worker can do with text labels. */
export type LabelTask =
  | { do: 'place'; most: number }
  | {
      do: 'breed';
      most: number;
      one: Labels;
      other: Labels | null;
      time: number;
      seed: number;
    }
  | { do: 'write'; one: Labels };

/** A finished photo. */
export interface Finished {
  /** The photo. */
  photo: Photo;
  /** How it looks. */
  look: Look;
}

/** What comes out of each task. */
export interface Results {
  /** Nothing. */
  open: null;
  /** The tints. */
  tints: Rgb[];
  /** A version. */
  first: Version;
  /** A better version. */
  polish: Version;
  /** A new version. */
  cross: Version;
  /** The vertices and triangles of each tint. */
  parts: Part[];
  /** The best photo. */
  finish: Finished;
  /** Text labels. */
  place: Labels;
  /** Better ones. */
  breed: Labels;
  /** The texts of labels, and how these look. */
  write: { labels: Written[]; look: Look };
}

const OPAQUE = 128;

/** Works on one picture. */
export class Workbench {
  /** The picture. */
  private picture: Picture | null = null;
  /** The light of the game. */
  private light: Light | null = null;
  /** What paints with some tints and a number of vertices. */
  private readonly painters = new Map<string, Painter>();
  /** What places text labels, once somebody wants some. */
  private signer: Signer | null = null;
  /** The cells of the picture. */
  private raster: Raster | null = null;

  /** Does something. */
  work(task: Task): Results[Task['do']] {
    if (task.do === 'open') {
      this.picture = pictureFrom(task.raster);
      this.light = task.light;
      this.raster = task.raster;
      return null;
    }
    if (task.do === 'place' || task.do === 'breed' || task.do === 'write') return this.sign(task);
    const { picture, light } = this;
    if (!picture || !light) throw new Error('there is no picture');
    if (task.do === 'tints') {
      const palettes = new Palettes(picture, light, task.grain);
      const first = palettes.first(task.count);
      return task.time ? palettes.evolve(first, task.time, new Dice(task.seed)) : first;
    }
    const shades = new Shades(light, task.tints);
    if (task.do === 'finish') return finished(picture, shades, task);
    const painter = this.painter(picture, shades, task.most);
    if (task.do === 'first') return painter.first();
    if (task.do === 'parts') {
      painter.load(task.one);
      return painter.parts();
    }
    const { one, time, seed } = task;
    const dice = new Dice(seed);
    return task.do === 'cross'
      ? painter.cross(one, task.other, time, dice)
      : painter.polish(one, time, dice);
  }

  /** Does something with text labels. */
  private sign(task: LabelTask): Results[LabelTask['do']] {
    const { picture, raster } = this;
    if (!picture || !raster) throw new Error('there is no picture');
    this.signer ??= new Signer(
      picture,
      Uint8Array.from({ length: raster.width * raster.height }, (_, cell) =>
        Number(raster.pixels[cell * 4 + 3] >= OPAQUE),
      ),
    );
    const { signer } = this;
    if (task.do === 'write') {
      signer.load(task.one.signs);
      const look = judged(signer.light(), picture, 1);
      signer.owners.forEach((own, at) => {
        if (own < 0) look.pixels[at * 4 + 3] = 0;
      });
      return { labels: signer.write(), look };
    }
    if (task.do === 'place') {
      signer.place(task.most);
    } else {
      signer.breed(task.one, task.other, task.time, task.most, new Dice(task.seed));
    }
    return signer.version();
  }

  /** Returns what paints, which takes a moment to begin. */
  private painter(picture: Picture, shades: Shades, most: number): Painter {
    const key = `${most} ${shades.tints.join(' ')}`;
    const known = this.painters.get(key);
    if (known) return known;
    this.painters.clear();
    const painter = new Painter(picture, shades, most);
    this.painters.set(key, painter);
    return painter;
  }
}

/** Tries several kinds of dots, and returns the best photo. */
function finished(
  picture: Picture,
  shades: Shades,
  { parts, vertices, ways }: { parts: Part[]; vertices: number; ways: Dotting[] },
): Finished {
  const plain = photoOf(picture, parts, { size: 1, all: [] }, shades);
  let best: Finished = { photo: plain, look: lookAt(plain, picture, shades) };
  const most = Math.floor((vertices - plain.vertices) / 3);
  if (most <= 0) return best;
  const dotter = new Dotter(picture, draw(plain, shades, 1), shades);
  for (const way of ways) {
    const photo = photoOf(picture, parts, dotter.place(way, most), shades);
    const look = lookAt(photo, picture, shades);
    if (look.score < best.look.score) best = { photo, look };
  }
  return best;
}
