// Lets somebody zoom and move a picture in its frame (docs/builder.md, "The frame").

import {
  Component,
  type ElementRef,
  computed,
  effect,
  input,
  output,
  signal,
  viewChild,
} from '@angular/core';

import {
  type Stand,
  type View,
  cornersOf,
  filled,
  moved,
  whole,
  zoomOf,
  zoomed,
} from '../core/framing';
import type { Raster, Spot } from '../core/shape';
import { Wheel } from './wheel';

const REST = 250;
const NOTCH = 0.0015;
const PINCH = 0.01;
const LINE = 33;
const STEP = 0.01;
const MANY = 10;
const ZOOM_STEP = 1.1;
const RANGE = [0.1, 20];
const ARROWS: Partial<Record<string, Spot>> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};
const ZOOMS: Partial<Record<string, number>> = {
  '+': ZOOM_STEP,
  '=': ZOOM_STEP,
  '-': 1 / ZOOM_STEP,
};

/** Where somebody has taken hold of the picture. */
interface Grip {
  /** The place of the pointer on the page. */
  from: Spot;
  /** What was in the frame then. */
  view: View;
}

/** Shows what becomes of a picture in its frame, and the picture itself while somebody zooms and moves it. */
@Component({
  selector: 'app-cropper',
  imports: [Wheel],
  templateUrl: './cropper.html',
  host: { class: 'flex flex-col gap-2.5' },
})
export class Cropper {
  /** The whole picture. */
  readonly raster = input.required<Raster>();
  /** Its size, and that of the frame. */
  readonly stand = input.required<Stand>();
  /** What is in the frame. */
  readonly view = input.required<View>();
  /** How many times as wide as high the result is. */
  readonly ratio = input.required<number>();
  /** Whether somebody can zoom and move it. */
  readonly isLoose = input.required<boolean>();
  /** Whether there is no result yet. */
  readonly isBusy = input.required<boolean>();
  /** Says that something else is in the frame. */
  readonly viewed = output<View>();
  /** What shows the whole picture. */
  private readonly canvas = viewChild.required<ElementRef<HTMLCanvasElement>>('canvas');
  /** The frame. */
  private readonly frame = viewChild.required<ElementRef<HTMLElement>>('frame');
  /** What is in the frame while somebody zooms or moves. */
  protected readonly live = signal<View | null>(null);
  /** What is in the frame now. */
  private readonly now = computed(() => this.live() ?? this.view());
  /** How large the picture is, in percent. */
  protected readonly zoom = computed(() => Math.round(zoomOf(this.now(), this.stand()) * 100));
  /** Where the slider is, in percent of its way. */
  protected readonly level = computed(() => {
    const [low, high] = RANGE;
    const share = Math.log(this.zoom() / 100 / low) / Math.log(high / low);
    return Math.min(100, Math.max(0, share * 100));
  });
  /** Where the whole picture is, in percent of the frame. */
  protected readonly place = computed(() => {
    const [low, high] = cornersOf(this.now(), this.stand());
    const { picture } = this.stand();
    const [left, top] = [0, 1].map((axis) => (-low[axis] / (high[axis] - low[axis])) * 100);
    const [width, height] = [0, 1].map((axis) => (picture[axis] / (high[axis] - low[axis])) * 100);
    return { left, top, width, height };
  });
  /** Where somebody holds the picture, or nothing. */
  private grip: Grip | null = null;
  /** Ends the wait for more turns of the wheel. */
  private resting: ReturnType<typeof setTimeout> | undefined;

  /** Draws the picture. */
  constructor() {
    effect(() => {
      const { width, height, pixels } = this.raster();
      const canvas = this.canvas().nativeElement;
      [canvas.width, canvas.height] = [width, height];
      const image = new ImageData(new Uint8ClampedArray(pixels), width, height);
      canvas.getContext('2d')?.putImageData(image, 0, 0);
    });
  }

  /** Takes hold of the picture. */
  protected hold(event: PointerEvent): void {
    if (!this.isLoose() || event.button || !event.isPrimary) return;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    this.grip = { from: [event.clientX, event.clientY], view: this.now() };
  }

  /** Moves the picture with the pointer. */
  protected drag(event: PointerEvent): void {
    if (!this.grip || !event.isPrimary) return;
    const { width, height } = this.frame().nativeElement.getBoundingClientRect();
    const [x, y] = this.grip.from;
    const way: Spot = [(event.clientX - x) / width, (event.clientY - y) / height];
    this.live.set(moved(this.grip.view, this.stand(), way));
  }

  /** Lets go of the picture. */
  protected release(): void {
    if (!this.grip) return;
    this.grip = null;
    this.commit();
  }

  /** Zooms to where the mouse is. */
  protected roll(event: WheelEvent): void {
    if (!this.isLoose()) return;
    event.preventDefault();
    const { left, top, width, height } = this.frame().nativeElement.getBoundingClientRect();
    const spot: Spot = [(event.clientX - left) / width, (event.clientY - top) / height];
    const way = event.deltaY * (event.deltaMode ? LINE : 1) * (event.ctrlKey ? PINCH : NOTCH);
    this.scale(Math.exp(-way), spot);
    this.wait();
  }

  /** Moves and zooms the picture with the keyboard. */
  protected press(event: KeyboardEvent): void {
    const [arrow, by] = [ARROWS[event.key], ZOOMS[event.key]];
    if (!this.isLoose() || event.ctrlKey || event.metaKey || (!arrow && !by)) return;
    event.preventDefault();
    if (by) this.scale(by);
    const step = STEP * (event.shiftKey ? MANY : 1);
    if (arrow) {
      this.live.set(moved(this.now(), this.stand(), [arrow[0] * step, arrow[1] * step]));
    }
    this.wait();
  }

  /** Makes the picture so many times as large. */
  private scale(by: number, spot?: Spot): void {
    const stand = this.stand();
    this.live.set(zoomed(this.now(), stand, zoomOf(this.now(), stand) * by, spot));
  }

  /** Shows the size that the slider says. */
  protected slide(share: number): void {
    const [low, high] = RANGE;
    this.live.set(zoomed(this.now(), this.stand(), low * (high / low) ** (share / 100)));
  }

  /** Takes a size in percent, or shows the old one again if the new one makes no sense. */
  protected type(field: HTMLInputElement): void {
    const wanted = field.valueAsNumber;
    if (wanted > 0) this.tell(zoomed(this.now(), this.stand(), wanted / 100));
    field.value = String(this.zoom());
  }

  /** Shows the whole picture. */
  protected hug(): void {
    this.tell(whole(this.stand()));
  }

  /** Fills the frame with the picture. */
  protected fill(): void {
    this.tell(filled(this.stand()));
  }

  /** Waits for more steps of the wheel or of a key. */
  private wait(): void {
    clearTimeout(this.resting);
    this.resting = setTimeout(() => {
      if (!this.grip) this.commit();
    }, REST);
  }

  /** Has the shape made of what is in the frame now. */
  protected commit(): void {
    const live = this.live();
    if (live) this.tell(live);
  }

  /** Says what is in the frame. */
  private tell(view: View): void {
    clearTimeout(this.resting);
    this.viewed.emit(view);
    this.live.set(null);
  }
}
