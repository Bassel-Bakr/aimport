// The edge of a side, which changes its width (docs/builder.md).

import { Component, computed, inject, input, signal } from '@angular/core';

import { type Side, WIDTHS } from '../core/panels';
import { Layout } from '../state/layout';

const STEP = 16;

/** Makes a side wider or narrower, and closes it if it becomes too narrow. */
@Component({
  selector: 'app-edge',
  template: '',
  host: {
    class:
      'edge focus-visible:after:bg-ring absolute inset-y-0 z-20 w-2.5 cursor-col-resize touch-none outline-none',
    role: 'separator',
    tabindex: '0',
    'aria-orientation': 'vertical',
    '[class]': "side() === 'left' ? '-end-1.5' : '-start-1.5'",
    '[attr.data-held]': 'isHeld() || null',
    '[attr.aria-label]': "side() === 'left' ? 'Width of the left side' : 'Width of the right side'",
    '[attr.aria-valuemin]': 'widths.least',
    '[attr.aria-valuemax]': 'widths.most',
    '[attr.aria-valuenow]': 'width()',
    '(pointerdown)': 'hold($event)',
    '(pointermove)': 'move($event)',
    '(pointerup)': 'isHeld.set(false)',
    '(pointercancel)': 'isHeld.set(false)',
    '(dblclick)': 'layout.resize(side())',
    '(keydown)': 'press($event)',
  },
})
export class Edge {
  /** The arrangement of the sides. */
  protected readonly layout = inject(Layout);
  /** The side. */
  readonly side = input.required<Side>();
  /** The limits. */
  protected readonly widths = WIDTHS;
  /** Its width. */
  protected readonly width = computed(() => this.layout.widths()[this.side()]);
  /** Whether the mouse holds it. */
  protected readonly isHeld = signal(false);
  /** Where the mouse would be if the side had no width. */
  private start = 0;
  /** In which direction the side grows. */
  private readonly way = computed(() => (this.side() === 'left' ? 1 : -1));

  /** Begins to drag it. */
  protected hold(event: PointerEvent): void {
    if (event.button !== 0 || !(event.target instanceof HTMLElement)) return;
    event.target.setPointerCapture(event.pointerId);
    const own = event.target.parentElement?.clientWidth ?? this.width();
    this.start = event.clientX - this.way() * own;
    this.isHeld.set(true);
  }

  /** Goes on dragging it. */
  protected move(event: PointerEvent): void {
    if (!this.isHeld()) return;
    const wanted = (event.clientX - this.start) * this.way();
    if (wanted < WIDTHS.closing) {
      this.isHeld.set(false);
      this.layout.close(this.side(), true);
    } else if (event.clientX !== this.start) this.layout.resize(this.side(), wanted);
  }

  /** Changes the width with the arrow keys. */
  protected press(event: KeyboardEvent): void {
    const by = { ArrowRight: STEP, ArrowLeft: -STEP }[event.key];
    if (!by) return;
    event.preventDefault();
    this.layout.resize(this.side(), this.width() + by * this.way());
  }
}
