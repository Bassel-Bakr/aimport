// A small field for the corners of a shape of one's own (docs/builder.md).

import {
  Component,
  type ElementRef,
  computed,
  input,
  linkedSignal,
  output,
  signal,
  viewChild,
} from '@angular/core';

import { LIMITS } from '../core/figure';
import type { Spot } from '../core/shape';
import { clamp } from '../core/vectors';

const STEPS = 100;
const NUDGE = 0.02;
const VIEW = 1.16;
const NEAR = 0.06;
const WAYS: Partial<Record<string, Spot>> = {
  ArrowLeft: [-NUDGE, 0],
  ArrowRight: [NUDGE, 0],
  ArrowUp: [0, NUDGE],
  ArrowDown: [0, -NUDGE],
};

/** Returns a corner on the grid of the field, and never outside of it. */
const inside = ([x, y]: Spot): Spot =>
  [x, y].map((value) => Math.round(clamp(value, -0.5, 0.5) * STEPS) / STEPS) as Spot;

/** Lets somebody move, add and take away corners. */
@Component({
  selector: 'app-corners',
  templateUrl: './corners.html',
  host: { class: 'flex flex-col gap-1.5' },
})
export class Corners {
  /** The corners, from -0.5 to 0.5 to the right and up. */
  readonly corners = input.required<Spot[]>();
  /** Says what somebody has made of them. */
  readonly changed = output<Spot[]>();
  /** The field. */
  private readonly field = viewChild.required<ElementRef<SVGSVGElement>>('field');
  /** The corners while somebody drags one. */
  protected readonly shown = linkedSignal(() => this.corners());
  /** The number of the corner that the mouse holds. */
  protected readonly held = signal<number | null>(null);
  /** The edges. */
  protected readonly edges = computed(() =>
    this.shown().map((corner, i, all): [Spot, Spot] => [corner, all[(i + 1) % all.length]]),
  );
  /** The line around the shape. */
  protected readonly path = computed(() => {
    const spots = this.shown().map(([x, y]) => `${x * 100} ${y * -100}`);
    return `M${spots.join('L')}Z`;
  });

  /** Returns where the mouse is in the field. */
  private spot({ clientX, clientY }: MouseEvent): Spot {
    const { left, top, width, height } = this.field().nativeElement.getBoundingClientRect();
    const size = Math.min(width, height) / VIEW;
    return inside([(clientX - left - width / 2) / size, (top + height / 2 - clientY) / size]);
  }

  /** Takes a corner with the mouse. */
  protected hold(index: number, event: PointerEvent): void {
    if (event.button !== 0) return;
    this.field().nativeElement.setPointerCapture(event.pointerId);
    this.held.set(index);
  }

  /** Moves the corner that the mouse holds. */
  protected drag(event: PointerEvent): void {
    const held = this.held();
    if (held !== null) this.shown.update((all) => all.with(held, this.spot(event)));
  }

  /** Lets go of the corner. */
  protected letGo(): void {
    if (this.held() === null) return;
    this.held.set(null);
    const isSame = this.shown().every((spot, i) => spot.join() === this.corners()[i]?.join());
    if (!isSame) this.changed.emit(this.shown());
  }

  /** Adds a corner on an edge, and holds it. */
  protected split(edge: number, event: PointerEvent): void {
    if (event.button !== 0 || this.shown().length >= LIMITS.own[1]) return;
    this.shown.update((all) => all.toSpliced(edge + 1, 0, this.spot(event)));
    this.hold(edge + 1, event);
  }

  /** Takes the corner under the mouse away. The field holds the mouse then, so it has to look for it. */
  protected removeAt(event: MouseEvent): void {
    const [x, y] = this.spot(event);
    const index = this.shown().findIndex(([u, v]) => Math.hypot(u - x, v - y) < NEAR);
    if (index >= 0) this.remove(index);
  }

  /** Takes a corner away. */
  private remove(index: number): void {
    if (this.shown().length > LIMITS.own[0]) this.changed.emit(this.shown().toSpliced(index, 1));
  }

  /** Moves a corner with the arrow keys, or takes it away. */
  protected press(index: number, event: KeyboardEvent): void {
    const way = WAYS[event.key];
    if (event.key === 'Delete') this.remove(index);
    else if (way) {
      const [x, y] = this.shown()[index];
      this.changed.emit(this.shown().with(index, inside([x + way[0], y + way[1]])));
    } else return;
    event.preventDefault();
    event.stopPropagation();
  }
}
