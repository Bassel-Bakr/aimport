// Finds the triangles or the text labels of photos in the background (docs/builder.md, "Photos" and "Text labels").

import { Injectable, computed, signal } from '@angular/core';

import type { Look, Photo } from '../core/photo/photo';
import type { Reply } from '../core/photo/photo.worker';
import { type Mosaic, Mosaics, type Order } from '../core/photo/mosaic';
import { type Ask, type Found, Search, type Seeker, type Wish } from '../core/photo/search';

/** What the search does. */
export type Step = 'nothing' | 'first' | 'enhance' | 'ending';

const MOST_WORKERS = 10;
const SPARED = 2;
const CELLS = 8_000_000;
const DELAY = 350;

/** Starts a worker that does one thing after the other. */
function hire(): { worker: Worker; ask: Ask } {
  const worker = new Worker(new URL('../core/photo/photo.worker', import.meta.url), {
    type: 'module',
  });
  const ask = ((task) =>
    new Promise((resolve, reject) => {
      const hear = ({ data }: MessageEvent<Reply>): void => {
        worker.removeEventListener('message', hear);
        if (data.error) reject(new Error(data.error));
        else resolve(data.result as never);
      };
      worker.addEventListener('message', hear);
      worker.postMessage(task, []);
    })) as Ask;
  return { worker, ask };
}

/** Knows the photo that somebody imports, also after the dialog was closed. */
@Injectable({ providedIn: 'root' })
export class Photos {
  /** The best photo so far. */
  private readonly best = signal<Found | Mosaic | null>(null);
  /** How far the first one was off. */
  private readonly before = signal(0);
  /** What the search does now. */
  readonly step = signal<Step>('nothing');
  /** What went wrong. */
  readonly problem = signal('');
  /** The best photo so far, if there is any. */
  readonly photo = computed((): Photo | null => {
    const best = this.best();
    return best && 'photo' in best ? best.photo : null;
  });
  /** The best picture of text labels so far, if there is any. */
  readonly mosaic = computed((): Mosaic | null => {
    const best = this.best();
    return best && 'labels' in best ? best : null;
  });
  /** How that looks. */
  readonly look = computed((): Look | null => this.best()?.look ?? null);
  /** How many percent closer it is than the one without the genetic search. */
  readonly gain = computed(() => {
    const score = this.best()?.look.score;
    return score && this.before() ? Math.round((1 - score / this.before()) * 100) : 0;
  });
  /** What the photo was made of. */
  private key = '';
  /** What works in the background. */
  private workers: Worker[] = [];
  /** What looks for the photo. */
  private search: Seeker | null = null;
  /** What starts it in a moment. */
  private timer = 0;

  /** Makes a photo, unless it is the one from before. */
  open(key: string, wish: () => Wish | Order): void {
    if (key === this.key) return;
    this.forget();
    this.key = key;
    this.step.set('first');
    this.timer = window.setTimeout(() => void this.start(wish()), DELAY);
  }

  /** Stops everything and forgets the photo. */
  forget(): void {
    window.clearTimeout(this.timer);
    this.workers.forEach((worker) => worker.terminate());
    this.workers = [];
    this.search = null;
    this.key = '';
    this.best.set(null);
    this.before.set(0);
    this.problem.set('');
    this.step.set('nothing');
  }

  /** Makes the first version. */
  private async start(wish: Wish | Order): Promise<void> {
    const { width, height } = wish.raster;
    const cores = (navigator.hardwareConcurrency || MOST_WORKERS) - SPARED;
    const count = Math.min(MOST_WORKERS, cores, Math.ceil(CELLS / (width * height)));
    const crew = Array.from({ length: Math.max(1, count) }, hire);
    this.workers = crew.map(({ worker }) => worker);
    const asks = crew.map(({ ask }) => ask);
    const tell = (found: Found | Mosaic): void => {
      if (this.search !== own) return;
      this.best.set(found);
      if (!found.isEvolved) this.before.set(found.look.score);
    };
    const own: Seeker =
      'labels' in wish ? new Mosaics(asks, wish, tell) : new Search(asks, wish, tell);
    this.search = own;
    await this.during(own, own.start());
  }

  /** Improves the photo until somebody stops that or it hardly gets better. */
  async enhance(): Promise<void> {
    const { search } = this;
    if (!search || this.step() !== 'nothing') return;
    this.step.set('enhance');
    await this.during(search, search.enhance());
  }

  /** Stops improving the photo. The last versions still finish. */
  stop(): void {
    if (this.step() !== 'enhance') return;
    this.step.set('ending');
    this.search?.stop();
  }

  /** Waits for something that a search does, and tells if it fails. */
  private async during(search: Seeker, work: Promise<void>): Promise<void> {
    try {
      await work;
    } catch (error) {
      if (this.search === search) {
        this.problem.set(error instanceof Error ? error.message : String(error));
      }
    }
    if (this.search === search) this.step.set('nothing');
  }
}
